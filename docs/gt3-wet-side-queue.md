# GT3 rain, seed 42: why the head of a queue slows

Investigation only. The accepted rolling-pass change is independent of
this incident. Do not remove the release speed limit on the basis of an
empty-looking lane.

## Replay

Use `cargo run --release -p sim-session --example drive_stage_check -- 42 8 target/w42.csv assets - wet`
on the R code, 8d9ae742. Read the first 142.05 s; displayed #10 and
#12 are CSV car indices 9 and 11. The full trace SHA-256 starts
22d49b7cc2ee0208. A private trace build also logged the actual
selected yield peer, its sensed position and speed, steering reference,
and braking constraints. Adding those observations kept the entire
142.05 s prefix byte-identical. In the normal CSV, opponent_id refers
to the old engagement and leadgap is a geometry proxy; neither reliably
identifies the opponent currently constraining the driver.

## What the cars did

* At 81.70 s #10's attack on #13 is suppressed and it keeps its
  +3.054 m offset. From 86.50 through 138.20 s it issues release_yield.
  The release checks a path back, and, if the path isn't ready, looks
  for the closest car on the return side within max(speed,15) metres.
  That car changes during the same release. This is not fixed by rank.
* A first edge departure occurs from 96.55 to 98.10 s. At 102.50 s
  #10's stabilisation estimate is 4.81 m left of centre and pointing
  outward by 0.21 rad. At the current lateral speed a simple 0.45 s
  extrapolation puts the projected outer flank over the white line.
  At 103.00 s the raw aiming point is 7.88 m, the clamped aim is
  6.98 m, but the track half-width less half the car is only 6.48 m.
  The heading and feed-forward curvature still use the untrimmed path.
* From 103.25 to 104.95 s #10's **centre** is outside the track.
  At 104.0 s the centre is 0.95 m out. #12 is only 0.97 m behind and
  2.44 m to the side. Equal solver forces on this pair first occur at
  104.15 s, then intermittently through 105.50 s. These are 10 samples
  at 20 Hz, not ten crashes; peak 35.56 kN.
* At 108.00 s the release solver for #10 sees #12 at -1.27 m,
  13.776 m/s, age 0.3167 s. Return is blocked by path_in_motion.
  The 15 m/s yield floor is binding. #12's safety and lead references
  both identify #10; its brake-only avoidance target is 11.82 m/s.
  #10 has a 15 m/s target for 107.00-110.85 s while #12's braking
  avoidance binds from 106.55-109.80 s. Thus the two cars slow each
  other; allowing #10 to accelerate unconditionally would not restore
  the missing side clearance before contact.

## Intervention check

The local tests only enable a proposed correction after 100 s to keep
the history identical until this interaction; full-start tests apply the
same rule throughout. Neither test overrides the speed limit or the
physics. For the 100-120 s window, count every car's 20 Hz sample with
positive car-contact force, negative centre margin, or speed <16.67 m/s,
respectively. These counts are neither unique incidents nor lap times.

| Trial | Contact | Outside | Slow | #12 clears #10 by 5 m |
| --- | ---: | ---: | ---: | ---: |
| R | 20 | 35 | 1,411 | 114.70 s |
| S1 local: match steering geometry to the road edge | 0 | 0 | 2,298 | 115.95 s |
| S2 local: also reserve adjacent width instantaneously | 0 | 0 | 2,505 | 116.55 s |
| S3 local: anticipate the squeeze and retain the reservation | 0 | 0 | 166 | 107.60 s |
| S1 from start | 102 | 0 | 1,274 | 111.30 s |
| S2 from start | 86 | 77 | 1,437 | 112.70 s |
| S3 from start | 0 | 0 | 476 | 107.55 s |

The first sampled motion change for the local branches is #10's steering
at 101.95 s. Getting the outer car back onto the road is not enough:
it can occupy the intended path of the next car. In the S3 local trial,
#12 is 7.14 m ahead by 108 s, travelling at 34.21 m/s, compared with
1.60 m behind at 13.62 m/s in R. But even that trial produced additional
contact samples after 120 s (4 to 10).

**All three variants rejected.** From the start, S3 first changes #3
at 38.60 s. Across the field it raises contact samples in 80-100 s from
10 to 30 and outside samples in 120-142 s from 18 to 53, including
34 for #21. This is downstream divergence, not proof that #10 caused
those incidents. No test-only switch, new production controller or
trial binary belongs in the release. Next, inspect the first changed
pair and its available escape space, including cars behind it, before
accepting any reservation. Require both a clear pass in the target
window and no new problems in the preceding and following windows,
then repeat all full-length dry and wet gates.

## Standalone check

After generating the baseline CSV above:

~~~powershell
python tools/audit_wet_side_queue.py target/w42.csv
python tools/audit_wet_side_queue.py target/w42.csv target/candidate.csv --fail-regression
~~~

Use Python 3.10+; no dependencies. The first command reproduces the R
measurements. The second accepts any new build's trace from the same
settings. It reports the first motion change per trial and returns 1
if any of the four windows worsens any of the three field counters.
It is not a substitute for visual review, safety assertions or full
races. A missing clear-time value is **not** a pass. The full test
matrix's measured window summaries are in
[gt3-wet-side-queue.csv](gt3-wet-side-queue.csv); experimental code
is not required to measure a new trace and is not included.
