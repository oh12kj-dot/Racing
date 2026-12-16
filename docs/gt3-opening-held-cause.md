# GT3 grid convergence and held-return causal audit

Native Aoyama 24-car fixed seeds. No active policy edits.

The race-state replay establishes two different mechanisms:
1. The start handover has only one axis. Dry seeds 40493 / 547197
   and wet seed 57631 all set the first merge target to the solo
   reference (24/24 each, actual destination mt, not initial offset).
2. An alternative route can be physically usable yet expose a later
   slowdown which is controlled by a different engagement policy.

For dry 40493, the paired #9 opening states are identical at +15.3 s
(334.135 m, 154.777 km/h). The stock authored hold moves toward the
solo line even before its zero-target merge begins at s=407.108.
P52's monotone splice took a certified +3.326 m shoulder instead.
At +16 s stock follows #6 and sees a 129.463 cap, brake 66.37%.
The trial follows the open route with a 212.629 cap and 0.13% brake,
reaching 602 m rather than 578 m at +21 s. These are real trajectory
and pedal changes, not extra time in an attack mode.

At +90.4 s P52 #16 (59.80 km/h; no finite forward safety limit) adopts
a raw 56.74 km/h release bound from #14, 9.47 m BEHIND, because the
return is blocked. #14 itself follows #16. The original pass opponent
was #17, not the return speed reference. Dry 40493 slow triples at
+45..135 grew from 3.2 s to 14.2 s and P52 was rejected. See the prior
native artifact checksums at 02982d4f.

Production dry 40493 stock also exhibits reciprocal cap: +104.8 s
#10 s=3839.739, v=73.023, selected peer #17 ds=-7.781 and bumper
gap 3.187 m. Raw cap 60.977. All four observed rear peers passed
the existing short held-path separation test; no nearby peers ahead.
The stock gate did not identify a slow feedback regime. The P52
instance is already congested but sits above the exact 54 floor,
so that separate floor gate rejects evidence.

The read-only id trace was byte-identical through 36,000 stock samples.
The geometry logger in this branch independently separates current
route ownership, braking-horizon and full look-ahead paint and legal
margins (with yawed body and actual tracking error) from mere permission
to return. This is a diagnosis, not grounds to weaken paint, brakes,
side clearance or approved return envelopes.

## Continuous physical evidence

Opt-in stock shape replay SHA-256 `5c428a18…` exactly matches prior
frozen stock G5/40493 +135s. At stock #10's cap, the actual path is a
completed Engagement offset; raw paint room >=1.671 m over 71.43 m
and >=1.741 m over a 21.46 m response span. Actual tracking error is
-0.003 m. All seven nearby rear peers pass the short retained-route
segregation check. A nearby negative control under the same clock has
an ahead car in the prospective space and negative raw paint margin.

P52 #16 is different. At s3485.133, its *completed* old offset now
projects raw paint margin -1.67 m and legal edge -0.67 m at +18.79 m,
and the short response alone already has -0.55 m legal. It is drifting
out. It cannot gain pace from the new retained-path proof. The cause
can be seen earlier at s3400–3410: the route bends outward as the solo
reference changes, but the natural return conflicts with #14.

The P52 two-phase shadow compares 25%, 50%, 75% and full return at the
actual first loss of painted-road reserve. At s3400.179, 50% restores
+0.339 m, 75% +0.841 m, full +1.350 m. All conflict with #14 on the
generic boxed sweep at time zero. Preserving the common prefix
passes the initial inherited conservative box, but those same
candidates worsen separation once they begin diverging (50/75%
+0.20 s, full +0.183 s). A positive longitudinal body gap is not
enough. None is approved. Shadow is byte-identical across the first
10,920 common samples; no P52 policy was changed or deployed.

## Independent dry held-route ablation (not the opening change)

64c921ae requires fresh complete observations, same planner owner and
endpoint, paint and body reserve along the continuation and every
nearby rival accounted for; any unclear rival or path falls back.
In the first two laps only a completed route can qualify. Accepting
the pace on the already committed path does not grant a sideways
return. Hard safety caps and controller are unchanged.

G5/40493 matched control and candidate exactly through +102.0 s.
#10 at +102.2 s: brake 32.86%→0, throttle 0→81.92%, target
80.55→188.14 km/h, no finite forward cap either side. At +104.8 its
actual speed is 73.03→144.60; no artificial pass/position rule.

| Full-race paired case | Finishers | Slow triples (s) | Passes | Hard car-ticks | Peak kN |
|---|---|---|---|---|---|
| dry G5/40493 | 24→24 | 5.0→0.2 | 9→13 | 8→2 | 180.23→78.70 |
| dry G5/42 | 24→24 | 16.8→14.2 | 8→12 | 12→12 | 157.56→157.56 |
| dry G8/40493 | 24→24 | ≥3.2→0.2 | 9→8 | 2→2 | 78.70→78.70 |

42 total touch ticks rise 468→504 and centre-off time 36.72→40.75 s.
No elimination of the unrelated 9.2 s stock longest train at 42.
G8/40493 all 24 cars completed one mandatory stop on laps 3–5.
Formula F5, ROAD R5, wet W5 and W8 opening control outputs all matched
(21,600 rows sampled at 5 Hz through +45s, seed 40493).

## Final dry paired matrix

Exact native 24-car races, 5/8 laps x 42, 40493, 547197, 66231.
192/192 finished both sides; all 96 mandatory stops exactly once on
laps 3-5. All 547197 rows identical (54,531 G5 and 90,659 G8), and
G8/66231 all 90,500 rows identical.

| Case | Slow triple seconds | Classified passes | Hard car-ticks |
|---|---|---|---|
| G5/42 | 16.8 -> 14.2 | 8 -> 12 | 12 -> 12 |
| G8/42 | 16.8 -> 18.8 | 1 -> 10 | 10 -> 10 |
| G5/40493 | 5.0 -> 0.2 | 9 -> 13 | 8 -> 2 |
| G8/40493 | 3.2 -> 0.2 | 9 -> 8 | 2 -> 2 |
| G5/547197 | 6.4 -> 6.4 | 8 -> 8 | 12 -> 12 |
| G8/547197 | 4.0 -> 4.0 | 13 -> 13 | 4 -> 4 |
| G5/66231 | 10.8 -> 0.8 | 12 -> 11 | 2 -> 2 |
| G8/66231 | 2.0 -> 2.0 | 14 -> 14 | 2 -> 2 |
| All eight | 65.0 -> 46.6 | 74 -> 89 | 52 -> 46 |

Aggregate longest 10.8 -> 9.2s, contacts 3278 -> 3309, centre-off
386.22 -> 397.72 vehicle-s, both spins remain, peak 184.13 kN
unchanged. G8/42 shows the strongest adverse contact deltas (468 ->
736 ticks), but all ten hard car-ticks are the identical pre-change
incidents. Sampled added late touches stayed below 6.75 kN. This is a
limited net improvement, not a no-contact or every-seed guarantee.

Runtime commit d80a2338 is checked against 64c921ae excluding the
opt-in trace, and repeats the +135-second exact native output.
f292554b exercise: same complete held path can accelerate on two
mirrored sides, but actual forward occupancy, fast rear approach and
future loss of painted-road margin keep the cap; new test part of
512 pass and 2 ignored driver suite.

## Continued opening investigation (production baseline 2ae200e7)

Read-only P52 and production replays matched their prior first 11,280
sampled rows. #16 production follows #14 at 78s; moving path clears
by +88.6 without the P52 aborted #17 setup. P52 #16 is genuinely
suppressed at +78, then completes its Engagement correction between
s3392.141 and s3393.169. The first held-path sample has +0.117m
paint reserve; next at s3394.202 is already -0.021m. Even at the
first complete sample ordinary full and partial routes are blocked
by #14 at t=0 and a protected shared-prefix check still vetoes.
Potentials tested at +85 were not held back by timing alone.

At admission, observed controller tick 4485 and s2947.085,
v229.555 km/h, target +3.000 m from q0 over 134.567 m,
and its own abort conflict station +369.567 m. Raw reserved paint
on the offered route reaches -1.807 at the known abort station;
the held q0 path retains +0.081 over that interval. #17 was
+12.556m away and faster by ~0.30m/s; #14 was +28.963m ahead.
Buffered coast return is not certified: #17 threatens the swept
body at +3.083s. A shadow using an explicitly hypothetical
-4m/s^2 avoids marked overlap, but owns no such brake schedule.
This admission readout matched 9,240 rows exactly.

An isolated policy ablation deferred only successful dry GT3
braking setups where raw route violates legal bounds before its
abort, q0 follows a non-slower lead on paint, and coast retreat
is blocked with ordinary margins. The gate is not valid for
deployment. On exact 2ae stock/40493 it first changes #10's
successful setup at +34.6 s1239.8, target 205.49 ->181.78. This is
a valid local fallback: #11 centre gap grows 9.1 -> 14.5m by +37,
brakes still zero; through +45 neither baseline nor trial has a
new collision, and deferral is up 29.3m/25.7km/h. But it moves #10
123.3m ahead of its original path by +60, redistributing later
traffic. A different pair (#14/#16) has a new 81.71kN contact at
+78.8; another reaches 90.87kN at +98.033. Slow triples 0.2 -> 7.2s.
Local viability did not imply a superior race trajectory. No
component of the blanket veto is shippable.

On independent exact 2ae+P52 control, the same ablation retains
the opening pair then removes the specific #16 late attack,
bringing +45..135 slow triples 9.4 -> 0.6 seconds. It still adds
a later #7/#9 58.48kN hit at +133.55, and fails stock badly.
The remaining question is genuine observed downstream connectivity
between an offered route and its controlled alternative, not
finding a better static margin at the existing blocked return.

## Independent #9-type smaller opening counterfactual

We did not re-use the braking-setup veto. Starting at published
2ae200e7, the exact P52 opening was replayed with a physically motivated
forward-shoulder reserve (same camera/driver, observed braking response,
raw current tracking, no rank or identification policy). In dry 40493
the condition admits #9's actual overlap against #8, centre 4.449m
ahead and closing 10.24m/s. On that same frame the alternative shoulder
already occupied by #17 ahead of #19 has 22.22m longitudinal room vs
26.92m required with response, so the #19 expansion is vetoed. The live
#9 continuation is preserved; at +15.4s ordinary blocked forward bound
159.0km/h is no longer binding.

One grant is already enough to expose the problematic late state.
The exact event chain has #9 first diverging +15.4, #8 +16.0,
#10 +16.2, #12 +16.8, #14 +17.2, #16 +17.6. The closing
#19 alternative isn't needed for the terminal queue. At +90.4,
the same later #16 pose as broad P52 persists (s3484.856, v59.798,
target60.486, infinite forward bound and zero throttle), under
EngagementAbort while the raw trajectory is drifting outward.
The candidate returns to an actual rear yield at +90.6, then resumes
pace only after a legal corridor opens. Multiple following cars build
a 5.4s train. Total triplets +45..135s: 0.2 s stock vs 7.4 s.
Hard count stays 2, but new #18/#20 contact 69.89 kN at +102.517
shows a displaced failure. Opening-only patch not qualified.

A separate shared-controller design should treat current lane reserve
and alternative re-entry as two decisions. Use the planner's exact
path transaction with curvature/steering, occupancy, paint and brake
tube before extending an owned move; reserve a recoverable end state,
re-evaluate that same tube instead of arbitrarily retaining a scalar
offset behind a new solo-line reference, and preserve the ordinary
safety braking and current higher-priority evasive path on failure.
If neither candidate can remain legal, do not promise pace or use a
lower side-traffic margin to get one. Compare against existing valid
passed and blocked examples independently before pairing an opening.
This is not a tested new policy or a claim that every race can avoid
ordinary mistakes and collisions.

## Deterministic corridor-relative fixture

Diagnostic commits b6b185de/43025888 on the isolated #9 branch captured
only observed poses, dimensions and velocity, and the actual Frenet path
plus static track/vehicle curves. The first 10,560 replay rows were
identical to the same native run without the logger. The fixture and
three tests are in diagnostic commits 13ac01be and dfcd98c8.

At s3393.169 (#16 first complete release), replacing a fixed offset
against the evolving racing reference with a C2 blend to the measured
track-width fraction restores raw-painted margin -1.700 -> +2.794m,
and legal margin -0.700 -> +3.794m; empty-road sampled dynamics fit.
The observed #14 still intersects the required reachable-box reserve
at +0.367s: 3.743m of longitudinal and 0.878m of lateral buffer absent.
Neither path passes. Removing only the competing #14 makes the
geometry candidate pass the local sweep; it is a discriminating
physical negative control, not an instruction to ignore #14.
With age plus reaction 0.3568s, optimistic acceleration after this
response cannot recover the lateral buffer. Even giving a no-delay
9.81m/s^2 longitudinal increment over .367s recovers only ~0.66m.
No new owner or acceleration is warranted at this snapshot.
No active late-only or combined patch was started. A genuinely earlier
committed, corridor-relative trackable guide with an enforceable brake
reserve remains an architecture task, not a scalar target adjustment.

## Proposed later route transaction (not authorized by current evidence)

At voluntary planning admission, a single ref-counted route transaction
would describe *one exact* piecewise Frenet guide plus the bounded
longitudinal acceleration schedule (response delay, pedal build-up,
grip/braking limits, remaining horizon) used to certify it. There are two
roles: the offered continuation and one legal brake/follow/re-entry
fallback. Both must end in a station/velocity/corridor from which the
ordinary planner can independently proceed. Re-evaluate the same route
and both forward/rear occupancy as fresh observations arrive. Never
publish a new target if actuator/geometry cannot realize the checked
path; path repair preserves existing ownership and steering continuity.
If cert fails, keep ordinary current route and hard safety priority,
and do not authorize an optimistic throttle grant or a late crossing.
Cancel/replan at latest certified horizon without extrapolating a
future peer's goodwill.

The earlier measured #16 admission around s2947.085 was checked with
a C2 offered shoulder and reserved return, using real observed peers,
static native corridor, body yaw, a signed -4m/s^2 after response or
a coast motion. Both fail the required occupied tube at +0.117s
against #17 (~-2.05m longitudinal / -3.14m lateral safety reserve)
before any signed brake has time to take effect. The empty-road
counterexample would genuinely fit and stay below sampled grip; the
later-only abort shadow which skipped entry therefore gave false
confidence. See pure read-only fixture a4ab7c86; 9,240 rows parity.
This is not proof that every alternate longitudinal schedule fails,
only that neither supported directly observed route is safe to
activate here with preserved margins. No controller changes were made.

Independent early screen with frozen narrow #9-style predicate:
G5/547197, 3, 73129 exact no-op, 48,600 matched rows; W5/547197 one
real observed shoulder grant retains extra clean gain (4 -> 5)
and alongside time (5.2 -> 6.8 pair-s at 5 Hz), no opening contacts.
W5/57631 another real but different grant gives one clean gain and
already fails a whole-lap regression: low triples0.4 ->2.0 and
hard12 ->16. The positive opening proofs cannot by themselves
justify release even within wet GT3.

Full wet independent paired 547197 is now complete. Narrow opening
versus native 2ae baseline: W5 triples 3.2 ->2.2s, hard32->18,
peak181.35->166.35 kN, passes4->5, 24/24; centre-off60.78->83.63s.
W8 triples3.2->1.0, hard30->14, same peak fall, passes5->4,
24/24 and 24 mandatory legal stops; centre-off57.43->65.23s.
The changed W5 downstream excursions cluster in actual moving/aborted
holds in sectors around s2066 and s3314, not the grid release itself.
This independent outcome verifies both a genuine opening benefit and
the still-missing late route contract. W5/57631 remains an actual
second independent +135s hard-impact regression, therefore these
positive subsets do not qualify the variant. All diagnostics were
private; no live branch or shortcut was altered.
