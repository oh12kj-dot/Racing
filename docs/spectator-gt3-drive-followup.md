# Five-lap GT3 follow-up (2026-12-11)

## Narrow line change: no release

Three fixed seeds (1, 4, 1812594824), 24 cars, normal desktop settings, five timed laps,
the same binary and stage assets in both arms. The unmodified comparison and the
narrow change differ only by the two local route offsets. Count running samples between
green +15 s and car's fifth timed lap crossing; the timeout is 660 s, and finish, retirement
and timeout are counted separately.

| Result | Rebuilt control | Two local offsets |
| --- | ---: | ---: |
| Sustained white-line excursions | 234 | 226 |
| More than 0.5 m outside | 162 | 163 |
| Car footprint overlap episodes, proxy for contact | 72 | 58 |
| Heading-loss episodes | 62 | 69 |
| Completed passes | 20 | 16 |
| Complete 5 timed laps | 69/72 | 65/72 |
| Retired / still not completed at timeout | 2 / 1 | 4 / 3 |

Not accepted: the one-lap improvement did not persist in the important whole-race
criteria. Neither pass aggressiveness nor tyre physics was changed.

## Slow hairpin: lane owner, not speed alone

Expanded the diagnostic to expose the active lateral-path owner, steering aim, geometry
and source state. In seeds 3 and 8, the 103 outside-white-line samples around 3.29–3.37 km
all belonged to an engagement path, not a held starting lane. Trace example seed 3 car 10:
around s=3339.5 m at 33.2 km/h, an abandoned pass still requested ~3 m outward of the
racing line. The commanded lookahead was 5.95 m and approached 5.97 m, versus a white
line near +6.0 m; the car's center crossed the white line. Four of five cars in those seed
logs were in the abort state at the first such sample; one was still alongside. Do not
tighten an alongside trajectory into its opponent or turn a general speed/grip reduction
into a fix for this mostly geometric control target.

Tested alternative in the isolated workspace: during a low-speed abandoned pass near
the tight hairpin, add a smooth body-width allowance to the lookahead and planner
target only when the driver has no active side-room obligation and does not perceive a
car within 19 m longitudinally. The new safety condition is mandatory: existing
side-by-side, avoidance, braking, passing authorization, physics and other tracks'
legacy preset logic are not intended to be touched. Test with the original line,
separately from the rejected route experiment.


### Follow-up candidates and why the timing matters

- Post-abort paint guard with an empty ±19 m longitudinal zone: the three
  one-lap checks and all three five-lap A/B pairs were byte-identical. It did
  not affect the reproduced events. A geometric unit test cannot establish
  activation in real traffic.
- Using the existing swept-space clearance test can activate the correction
  where a vehicle is nearby but outside the correction's corridor. In the
  three one-lap checks the target hairpin changed from 8 to 7 episodes, but
  overall white-line excursions stayed at 45; contact proxies rose from 31
  to 33 and passing fell from 3 to 2. Do not loosen this further blindly.
  In the seed-3 probe, the remaining 15 off-line samples in the hairpin had
  an active obligation to leave another car room.
- Trace back from the white-line crossing: the affected engagements in the
  two source traces actually start around s=2,958–2,974 m, about 340 m before
  the problem bends. Several proceed alongside and then reach Abort in the
  3.25–3.30 km range. A precheck applied only after 3.05 km misses these.
  Test an upstream test of the held path, not a late steering override.

- Swept-space guard, full five-lap trials (three paired seeds): 234→226
  overall white-line excursions, 32→27 in the low-speed hairpin band,
  20→23 completed passes, 69→71 timed finishes; the footprint contact
  proxy rose from 72 to 81 and the exit band at 3.47 km rose 32→39. It
  was not accepted. Finishes alone would hide this trade-off.
- Preflight beginning at 3.05 km did not change the one-lap source traces.
  Moving preflight upstream so that a held path also includes the tight
  bend reproduced the cause differentially: first differences around
  69–72 s at the start of the attacks. Three one-lap samples with the
  upstream experiment: 45→25 overall excursions; 8→0 at 3.29–3.37 km,
  31→17 contact proxies, but 3→0 completed passes. This is not merely
  a reactive steering effect, nor a release candidate on one-lap results.
- Exact previously installed DLL, three 5-lap benchmark runs: 240
  white-line episodes, 26 completed passes, 66/72 completed five timed
  laps. Do not substitute that baseline for a paired trial baseline.

- Final upstream preflight, five-lap three-seed result: full metrics {'off': [234, 137], 'deep': [162, 103], 'spin': [62, 60], 'hits': [72, 49], 'passes': [20, 2], 'finish': [69, 70], 'dnf': [2, 1], 'timeouts': [1, 1], 'sector': [32, 0]}. Controls in the newer DLL with preflight disabled matched archived one-lap controls byte-for-byte on seeds 3 and 1812594824. The desktop shortcut target and arguments were verified unchanged. The next design should seek a feasible two-car path and later attempt opportunity rather than suppressing every approach; hold the validated side room whenever the cars overlap.
