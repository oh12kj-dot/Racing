# GT3 moving return: timing and body-clearance audit

Baseline: a7770c11. The two counterexamples are positive fixtures generated
by the **rejected** launches 0103ad98 and e528950b. Neither launch belongs in
the baseline, and an experiment that mechanically accelerates these
particular vehicles does not establish a safe handback.

| 10 Hz replay | First in-flight return | Bumper margin | Side margin | Ego body-to-paint margin |
| --- | ---: | ---: | ---: | ---: |
| 0103ad98 G8/66231 #16 / #17 | 96.1 s | −4.083 m | −0.507 m | −1.751 m |
| e528950b G8/44213 #10 / #12 | 93.3 s | −3.358 m | −0.688 m | −1.631 m |

Margins use the actual GT3 trim's dimensions projected into track axes
using measured body heading. They are a coarse screen, not a contact
solver or a prediction of whether a driver can accelerate. Negative on
both axes means separation has not been demonstrated; it does not imply
the oriented bodies certainly touch.

By +100.0 s in the first race, and +97.0 s in the second, ego is inside
the paint and FreeAir, but the peer is still longitudinally alongside.
The remaining bumper and side margins are −2.057 m and −0.002 m
(first), −2.681 m and −0.140 m (second). The peer is slower than ego
by 1.55 and 0.98 m/s respectively, measured by centred differences,
but the lateral gap is contracting rather than opening. Ego's observed
minimum side reserve is not restored by making up a notional rear gap.
The absolute peer and ego brake pedals are near zero at these exact
checkpoints; the peer is already limited by the earlier braking wave
and holds a lower target, not necessarily pressing a brake at every tick.

In the first witness there are 90 FreeAir/release_yield/path_in_motion
frames in +95–105 s. The first to pass the coarse screen (0.30 m paint
plus either 2 m bumper or 0.30 m side margin) is +101.9 s, late in the
queue. In the second witness none of the 66 such frames in +92–102 s
pass even this static screen. The strict separated-follower condition is
not simply over-conservative: both cases fail the initial body-clearance
test for a same-time longitudinal handback. Do not borrow the Formula
gate's 2 m bumper allowance as if present, and do not equate an infinite
ordinary cap with a conflict-free held trajectory.

Both leads were already oscillating long before the queue. #16 runs from
+7.17 m to −2.36 m to +8.31 m lateral over +90.0–95.5 s; #10 runs
from +7.10 m to −1.93 m to +8.12 m over +86.5–92.5 s. At those
pre-contact times the release code is typically already reporting
`traffic`; the queued `path_in_motion` and its 15 m/s floor are downstream
of a failed separation, not the first cause. The original intended
opponent (`opp`) is not the selected return-side peer; #13 is 162 m ahead
of #10 at +97 s, while #12 is withholding progress alongside it.

Read both cars from the very same simulation frame with:

```powershell
py tools/audit_return_footprints.py target/exp/rel8-G8-66231.csv 16 17 95 105 --assets assets
py tools/audit_return_footprints.py target/exp/small135-G8-44213.csv 10 12 92 102 --assets assets
```

The CSVs are from the diagnostic binary and can be generated from the
candidate hashes with the procedure in `gt3-launch-witness.md`; for the
second command an export ending at 135 s and stride 6 is adequate. Use an
asset directory matching the tested expanded grid. The script does not
infer a return-side peer from `opp` and deliberately rejects nonlocal
pairs. A separate matching delayed-snapshot trace should check all peers,
usable limits vs paint, steering authority and deliverable brake before
any change can authorize handback.

## Current production witness, no launch edits

The exact a7770c11 G8/66231 run reproduces an earlier version of the
physical contact (at +93.100 s, #10 vs #12, 61.92 kN), and also a second
queue in the last lap. At +748.0 s #16 is FreeAir and in an aborted
engagement, holds a 69.66 km/h target with no forward lead, and #5
brakes against it. By +750.0 s #16 is at a 54 km/h release target and
#5/#11/#23 are slowed behind; #15 rotates after the queue already
began, so that spin is not its initial cause. In a connected-group
screen the longest below-70 km/h train is 10.4 s from +748.6; below 60,
8.6 s from +750.0. All 24 finish and stop legally, with 11 completed
passes, two yaw excursions and 89.8 vehicle seconds below 60 on a
fast profile. The similarly aligned dry 44213 full control had 1.1
vehicle seconds and no sub-70 triple; wet 42 had a 0.2 s sub-70 screen.

A read-only observer on a777 reproduced all 25,200 exported car records
through +105 s. At absolute tick 5736 (green+93.600), #10's held
offset path still ends at 1.01878 m. The unconstrained aim is outside,
and the side-clearance calculation wants even farther outward
(wanted 8.394 m vs requested room 8.917 m). The hard road bound
clips aim to 6.982 m, turning the room request inward at the edge.
The observed projected width is 1.659 m, max deliverable braking
11.473 m/s², delay 0.300 s and response tau 0.467 s. This happens
after the first contact, so it cannot by itself explain where that
contact began.

At the end of the same path, an already-adopted 1.01878 m endpoint is
overwritten by the old 3.0 m attack offset. The planner starts a new
97.37 m outward transition even while #12 is alongside at around
+97.2 s and its measured longitudinal clearance cannot certify
handback. In the e528950b fixture this exact lifecycle repeats on the
blocked 1.02092 m endpoint; still-motion length is 99.74 m at the
queue speed, then a new 84.44 m expansion starts. A status field
reading "path_in_motion" is literal: the inherited request has given
the position-based transition almost another hundred metres, not a
new independently approved route.

The isolated c60e0865 experiment adopts only a completed same-side
safety-adjusted endpoint while a dry GT3 return is still blocked and
the view fresh. It preserves the release start and opponent, still
runs the normal geometry and traffic checks, and never grants extra
pace. It does not alter an in-flight path or publish a change. This
is a lifecycle correction only; no claim it prevents the existing
off-paint accident at +93.100 without separate qualification.
## Runtime candidate evaluation

Full normal G8/66231, neither arm with any standing-start changes:

| Metric | a7770c11 | c60e0865 |
| --- | ---: | ---: |
| Finishes and legal pit windows | 24 / 24 | 24 / 24 |
| Passes | 11 | 13 |
| Connected triple or larger below 70 km/h, longest | 10.4 s | 2.0 s |
| Connected triple or larger below 60 km/h, longest | 8.6 s | 0.0 s |
| Fixed line3, existing audit_release_queue, longest | 5.8 s | 2.0 s |
| Fastslow vehicle-seconds | 89.8 | 6.1 |
| Yaw excursions | 2 | 0 |
| Hard samples above 50 kN | 6 | 10 |
| Peak contact | 89.43 kN | 125.91 kN |

The simple connected-group screen uses 0.2 s samples, outside the pits,
solo profile >110 km/h and connections for 0.5–20 m centre-to-centre
longitudinal separation (with wrap) plus <2.5 m lateral separation.
It follows overlapping membership between successive frames. The
fixed-triple production audit is stricter; the two durations should not
be conflated. The early +93.100 s impact was unchanged. A different
CornerMistake contact at +129.100 s (#22/#23) is not by itself evidence
of a fault. The candidate remains **unqualified** because a new rear-end
traffic chain occurs at +748.767 s (#21/#18 at 125.91 kN; #18/#12 at
+749.067 s, 68.35 kN). This too is not a count of unique crashes.

At +748.200 s #21 requests 91% throttle at 122.76 km/h and sees a
136.27 km/h ceiling assigned to #12. #18 is only 9.10 m ahead,
0.71 m to the side and at 106.15 km/h. At +748.400 #18 brakes with
55% pedal at 97.65; #21 still has 58% accelerator plus 21% brake
and 126.16 km/h. At +748.600 the centre gap has reached 6.19 m,
the closing speed is 29.72 km/h, and the forward cap remains tied
to #12. The CSV lead may differ from other risk contributors, so
the min-over-peer witness must next establish precisely what the
tracker predicted about #18. Do not fix this by exempting the leading
car from context-aware braking or declaring all impacts unacceptable.

The focused unit test passed. Exact a7770c11 G8/44213 and wet W8/42
matched all 32,400 records each through 135 s. In the full dry G8/44213
the first difference was #24 at +750.3 s, but the finish, 24 legal pit
windows, 14 passes, 1.1 fastslow car-s and 85.29 kN peak all matched. The dry 66231 candidate first differed
in #7 at +76.3 s, where it kept the completed path and shifted
"path_in_motion" to an ordinary traffic-blocked return, with unchanged
longitudinal target. This is not a GT3 launch fix and changes no
0–100 times in those three runs.
The independent selected-peer observer (03fb9ce0, audit only) matched
17,984 car samples in the 1 Hz export through +753 s. It logs the
60 Hz decision itself from each complete delayed view. At +748.200
both #18 and #12 were in-path **and overlapping** for #21. #18 had
4.249 m of corrected bumper gap and modest observed deceleration
1.298 m/s². The expected cap was 38.067 m/s (137.0 km/h); the
ordinary stopping cap was 29.814 m/s (107.3 km/h). The farther #12
expected cap was lower (37.724 m/s) and therefore won. By +748.400,
#12's observed braking had increased to 7.327 m/s², but #18 remained
at 1.362 in the delayed observation, so #12 still won. #18 first
became the more restrictive peer later, and by +748.700 it had a
0.254 m corrected bumper margin and 12.003 m/s² observed deceleration.
The +748.767 contact did not occur because #18 was absent. The
ordinary stopping bound would protect earlier in this particular
frame; the model's normal expected headway was overly optimistic for
the actual compression. Other trials have shown that enabling ordinary
braking broadly on accelerating or parallel cars reintroduces false
queues; it cannot be inferred from this single witness as a general fix.