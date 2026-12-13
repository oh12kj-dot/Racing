# Five-family Aoyama recovery experiment

The old benchmark harness configured APP mixed=2 even after the desktop
added Mesa and Ion. The paired harness uses APP mixed=3 and ordered
roster [Crest, Flare, Ridge, Mesa, Ion, Ridge] per six slots, plus the
installed specifications, APP's normal race-start configuration, and
installed venue geometry. All tests use the former production taillight
release for the shared SimAssets and installed DLL denominator.

At s = 3318 m on Aoyama, for a representative near-road recovery from
t = +9 m to a t = +6 m aim 20 m ahead, assuming that 20 m is straight
predicts -8.5 degrees bearing, while the true world-space vehicle-to-aim
vector points +17.5 degrees. This can select the wrong steering direction
even though the laterally clamped target itself is valid. The experiment
uses the existing exact-world bearing once the existing recovery law has
already been selected and has finished settling; neither initiation,
rejoining speed, lane cap, tire behavior, nor traffic detection is changed.

Experimental switch RACING_RECOVERY_TRIAL=world. Never ship the experiment
DLL or the environment switch. Promote only a version that passes starts,
timed finishes, pace, contact proxies, road departures and genuinely
sustained passes across matched 24-car five-lap seeds, with comparison
also against the exact installed DLL. Any adverse result prevents release,
even if the expected sign defect is independently proven. Contact samples
are geometric rectangle overlaps, not measured impact force.

Reproduction from primary checkout:
  python build/race-dynamics-review-20261212/aim_diagnosis.py assets/tracks/aoyama_ring.frames.json
  python build/race-dynamics-review-20261212/expanded_gate.py world

For each 5-lap seed, use expanded_probe.py with the source game content dir,
seed, path to output CSV, DLL path, and 5. Control and trial use world.dll,
with RACING_RECOVERY_TRIAL=stock and world respectively. Installed uses
the exact app DLL. Seed set 1, 4, 1812594824; off, deep-off, and contact
measurement are consistent with the earlier benchmark's filters.

## First completed gate

The shipping binary and the rebuilt disabled-arm control produced identical
full traces in all three races. The unrestricted world-bearing arm is
rejected: finishes 69 to 48, contact proxies 86 to 89, genuine passes 99
to 88, and median finish time 484.12 to 502.20 s. An apparent improvement
in event counts is exposure-confounded. Seed 1's first extra retirement
was car 20 at 359.85 s / s=139.4 m; car 23 was almost aligned 3.9 m
behind and retired 0.95 s later. The entire 22-car retirement chain was
DNF_OTHER as it propagated backward down the straight.

The guarded arm preserves the traffic hold state and exact stock bearing
for errors below 0.045 rad, blending only across non-negligible geometric
error. It is separate from the broad arm and from any powered-crawl work.

The actual production Beached incidents (seed 1 car 12 and seed 4 car 2)
were isolated slow stalls for ~30 s of powered 0.32 throttle with no lead
car or brake demand. Do not attribute them to the possible but unobserved
crawl timer/traffic exception interaction. The warm-pose backout fixture
reuses the real race and fails closed if the stalled pose is not reproduced;
it changes only legal driver controls and does not move bodies directly.

## Bearing result and independent crawl tests

Guarded totals: finishes 70/72 (69 stock), contact proxies 81 (86),
deep offs 141 (173), genuine passes 93 (99), median 487.45 s (484.12).
Rejected because the sustained pass gate failed.

Wrong-sign-only totals: finishes 70/72, contact proxies 74, deep offs
162, genuine passes 90, median 480.10 s. Rejected on sustained passes.

The two warm crawl fixtures replay exact five-family APP simulation with
the static venue barriers, and assert original car pose +/-0.12 m station,
+/-0.06 m lateral, and <0.10 m/s. True case mapping:
- Seed 1, car ID 11, tick 19284 (s 277.6716, t -20.94266)
- Seed 4, car ID 1, tick 25941 (s 406.1375, t 12.86065)

Straight reverse power .42 is legal and rolls 1.549 / 2.415 m, respectively,
but returns to zero speed immediately at handback. Seed 1 backs outward;
seed 4 comes inward then stops. Neither fixture is a recovery.

Forward low-slip ramp retains steering and has no other contacts or brakes.
It proves that the stall is a low-powered idle equilibrium, not ignored
driver input: seed 1 gains 3.534 m along its own nose, and a little inward
lateral progress at about 0.50 m/s, then stops on restoring .32. Seed 4
moves outward by about 4.87 m, so forward thrust is unsuitable while its
nose actually points away from the road.

Two additional isolated race arms were started on the same 3 x 5-lap matrix:
- traction: a sustained but bounded low-slip launch aid (max .50 power,
  tapers to the original .32 no later than 2.2 m/s, max 27 seconds, requires
  active Crawl, 3 s near-zero speed, no nearby traffic, whole car outside).
- inward: same with a continuous real-world nose-inward gate and immediate
  abort when that gate ceases to hold. It excludes the seed-4 warm mechanism.

Separate seed-4 reverse-turn warm fixture steers during the same slow
backing maneuver, instead of confusing straight inward translation with
alignment. It rechecks projected body support and clearance every tick.
None of this experimental code has been installed.

## Inward recovery selection

All three matched five-lap inward trials are complete. Seeds 4 and
1812594824 are byte-identical to stock. Seed 1 stays bit-identical until
the sustained-stall aid engages at tick 18895. Stock car 12 retires
Beached at 339.35 s. The inward aid allows it to return under normal
steering and be aligned for one second beginning at 343.8 s, reaches
61.35 m/s back on the surface by 358 s, completes a valid measured pass
on car 21 at 495.4 s, and finishes five laps at 516.75 s.

Paired stock -> inward, 72 race entries: finishes 69 -> 70; DNF 2 -> 1;
white-line excursions 234 -> 233; deep 173 -> 173; heading losses 63 -> 63;
contact proxies 86 -> 86; genuinely sustained passes 99 -> 99; median of
seed medians 484.12 -> 485.35 s (under five-second allowance). The earlier
generic gate also requires improving heading/deep departure counts and no
reduction in the internal AI decision-label counter. It therefore prints
false (labels 9 -> 8). That is disclosed and not called a passed generic
gate. Parent's recovery-specific physical criteria value completion of a
recovery after an incident, and verify no adverse genuine pass, contact,
deep-off or matched pace change.

Seed 4 backout while turning reduces heading error relative to the nearer
parallel track direction: track-relative yaw 2.143 -> 2.540 rad
(distance to pi 0.999 -> 0.602 rad). It then stalls 2.6 m outside.
Reversing is not part of the promotion.

Source promotion patch: inward-promotion-review.patch (git apply --check
succeeds against the main checkout). Clean source was built separately
under build/race-dynamics-promotion-20261212. Release candidate DLL
SHA-256: 54A7B57DC543676A504B4403F57CA48A0B0115524BD83462AD4D7517505AAA8B.
The clean binary contains no environment-controlled trial, other recovery
arms, logging, or direct pose changes. Run check-clean.ps1 in the promotion
workspace for an exact prefix replay through 361 s.
