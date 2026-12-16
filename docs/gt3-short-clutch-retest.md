# Minimal GT3 clutch feedback retest after midrace improvements

Exact base: deployed 87171c17. None of the launch experiments in this
document is part of that release. We retain the engine map, idle,
initial clutch opening (60%), gear logic and traction cap.

## Short feedback alone: 5207057c

The one-time take-up reads the shorter-delay existing ego speed input
until the normal signal confirms 3 m/s or gear one is no longer active.
F1/ROAD configuration does not arm it. This makes clear-air movement
somewhat quicker but amplifies braking waves when the existing
single-line forecast misclassifies the parallel grid.

| 11 matched starts, 24 cars each | Dry, median / p95 / max | Wet, median / p95 / max |
| --- | --- | --- |
| 87171c17 | 5.692 / 6.639 / 7.464 s | 8.689 / 10.818 / 11.499 s |
| 5207057c | 5.558 / 6.837 / 8.269 s | 8.652 / 11.636 / 12.805 s |

The trial was faster in 119/144 dry and 68/120 wet paired starts.
Pre-100 braking increases from 7.67 to 12.97 dry car-s and 37.67
to 45.23 wet. Dry #19 G5/547197 loses 2.831 s, not an acceptable
trade for the small median gain. No contacts through +17 s in this
minimal arm or the exact controls.

With +4.9 s still in grid hold, #17 is at t=-0.173 m while #14 is
21.03 m ahead and t=-3.966 m. Almost no lateral motion, #14 is
accelerating at 92.23 -> 93.55 km/h; nevertheless #17's target
falls to 87.18 km/h behind that adjacent-column car. #19 brakes
for its actual column neighbour #17, whose braking is now real.

Read-only observer 7aed46f5 mirrors this mechanism in G5/3 and
matches all 24,480 exported rows. At +4.500 #9 sees #8 laterally
4.324 m apart (almost no lateral drift), physically overlap=false,
yet solo-line predicted in_path=true. Because it also reads an
anomaly it limits #9 to 19.355 m/s against 20.468 sensed. The
following #11 sees actual in-column #9 braking by 6.204 m/s2 at
+4.800 and applies the normal safety response, which then propagates
to #13. Do not remove genuine later braking to solve the false lead.

## Use the held columns, without relaxing physical overlap: 9a4291b0

A separate patch preserves the physical width, measured lateral drift
and actual overlap checks but projects with the committed direction
only where the ego's paired hold spans the forecast plus observation
delay. There is no new authority to change lanes. It removes much
early false braking, but by itself creates a real +7.450 G5/3 contact
(#24 into #22, 92.00 kN) and +6.883 G8/44213 (#23 into #21, 79.94).
In G5/3 at +6.900, #24 still commands full throttle at 130.91 km/h
with a 144.87 target, #22 at 110.06 brakes 46% only 8.55 m
centre-to-centre ahead, and the lateral bodies overlap. The cap then
arrives too late for the measured bumper closure. Do not ship the
unprotected frame correction.

The next isolated test b8c60e38 retains the above and imposes only
a positive-demand limit on actual occupied, closing corridors before
handoff. It spends only the measured bumper gap above the existing
reserve over the normal reaction/forecast interval, cannot raise any
other target, and cannot grant a new brake or change merge authority.
It is a forward-traffic hypothesis, not a general change to midrace
pack behaviour. It has to pass both early wet/dry contact tests and
the full-race regression controls before release.

## Guarded results: early improvement, independent dry and wet failures

In 264 matched launches there is no contact through +17 s. Compared
to 87171c17 the guarded b8c60e38 dry median/p95/last become
5.516/5.906/6.638 s, and wet 7.593/9.616/10.559 s. Brake exposure
falls to 3.15 dry and 12.22 wet car-s. This is valid evidence for
the early physical guard, not release qualification.

* G8/44213 dry through +135: 0.3 -> 31.8 fastslow car-s. A new
  connected sub-70 group lasts 6.4 s from +95.4, below 60 for 5.4 s.
  At +97 #10 is marked FreeAir / release_yield / path_in_motion and
  capped at 54.0 with no front lead, #12 alongside behind targets
  42.16 in avoidance. The on-release midrace correction does not
  guarantee this early adverse trajectory is solved.
* G8/66231 dry full: all 24 finish and stop legally. Relative to the
  deployed composite, passes 14 -> 10, fastslow 3.9 -> 8.6, hard
  samples 2 -> 8, peak 61.92 -> 192.43 kN. The peak is #9
  CornerMistake and #11 touching at +118.95, and should not on its
  own be interpreted as an objection to *any* natural driver mistake.
* W8/42 wet through +135: 7.9 -> 59.0 fastslow car-s. At +98.12 #9
  spins and at +102.067 contacts #10 while rejoining (145.30 kN
  versus 57.81 stock peak). Below-70 connected group lasts 11.4 s,
  below 60 for 4.8 s. The earlier predicted improvement before
  reaching 100 says nothing about this wet traffic wave.
* G5/3 also reinstates the published complaint to #2: baseline no
  StartYield braking over 280–430 m, trial peak 66.9% brake at
  343.823 m, ordinary safety infinite. #1 has pulled 47.3 m ahead
  by +17 s. A 340 m test cutoff hides it.

Do not release either carveout or detune the existing midrace solution
merely to make the launch table green. Dry failed independently of wet.
The full launch counterexample is reproducible through these controls.
The published 871 package remains an improvement only to midrace.

## Handoff observer on the rejected launch: downstream only

Read-only a3acb2f9 returned identical 60 Hz data up to +17. At tick
905 the exact delayed #2 is s343.823, has a committed 126.805 m
lane merge away from #1: nominal t progression -4.443 -> -4.885 at
+0.45 s and -5.010 by +0.90 s. #1's own observer says clear=false
and no merge, held lane t +0.946 -> -0.133 at +0.45 s.
Measured done on #2's same snapshot: peer #1 ds +2.830 m,
s_dot47.781 vs ego41.730 m/s (opening +6.051), lateral centre gap
5.414m and observed convergence 0.986m/s. Current robust regular
in-path cap is infinite; StartYield crossing=None projects a solo
line t=-4.967 and yields speed 34.237 m/s. The existing parallel
exception rejects both relative speed mismatch (>3m/s absolute)
and lateral convergence (>0.45m/s). Widening either constant alone
would be unsafe. The qualitative witness is that signed
longitudinal clearance grows while the actual committed path
retains lateral clearance under its own short response clock.
Any independent change must qualify that geometry in the **published**
version, not turn off caution solely to fix a rejected launch.
