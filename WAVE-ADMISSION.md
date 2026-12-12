# Shared braking-wave admission canary (not released)

This experiment is isolated on the reconstructed exact A4 source. The
candidate evaluates stored LateralPath offset, derivative and roadway
heading with world-frame OBBs through the public braking wave; the
continuous sweep clips relative-center intervals against both bodies'
axes and bounds their changing support. Its compressed longitudinal gap
is a conditional matched-pace headway, not knowledge of a private peer
plan. Public-line versus held-lane hypotheses are recorded separately.

- Read-only observer exact: 4,848 matching ABI rows, all force episodes
  reproduced. At admission tick 9121, reserve -2.414m and stored candidate
  OBB overlaps public-line peer about 6.07s later (linear sweep 5.93s);
  held-lane alternative remains Clear. Correct interpretation: candidate
  did not demonstrate robust room, not "peer will steer into ego".
- Do not decline just for negative headway. The general trial requires
  prescribed body overlap through the braking wave, compressed reserve,
  current already-shared lateral lane and both near-term causal branches
  warning. Otherwise keep existing legal behavior. A defer uses ordinary
  lane/pacing; no new stop command or rank/track specificity. The canary
  activation-at-tick is an experimental A/B boundary only, and general
  qualification starts the same rule at tick zero.
- Identical signed positive/negative fixture uses the same public Aoyama
  corner, speed, gap and box sizes. Unseparated geometry compresses and
  overlaps; contained legally separated lane does not overlap in either
  hypothesis. A completed legal pass is not a forward admission risk.
- Actual paired native seed181 target: exact prefix until first changed
  position row t150.05. In t147–158 true solver contact 218 samples,
  65.986kN peak, 6.262kN·s to zero, with no new force in that interval.
  No parking: 114.9km/h at t155 and 63.3km/h t157. Arm retains fallback.
- Independent seed1 opening remains unchanged from A4 through 50s;
  its separate #9/#11 contact survives (113 solver samples, 48.547kN).
  Therefore this cannot justify adopting A4 as a bundle. More qualification
  compares opening and entire-field race outcomes separately from target.

Independent seed4 at 76s (same reconstructed A4 DLL, arm off/on) changed
first only t63.30 following a qualifying deferral. All native physical
forces t57–76 drop from 13 samples, 26.723kN peak, 259.596N·s (#8/#9
later) to none. Both center-off counts zero. #1 minimum bend speed
34.21→45.21 km/h; don't infer the deferred actor pair is identical to the
later contacting pair. Native older seed4 through 65.05s (independent
verified clean-pass setup) is 31,224 ABI rows exactly unchanged against
older A4, all nine measured sustained passes retained. Neither of the
two accepted owned proposals in that race shows wave overlap.

General-on opening sample: first 50s identical across seeds 1,4,181,
whole 64s identical for seed37. In seed4 deferral first occurs after the
50s boundary. Independent A4 seed1 problem remains 113 solver samples
of #9/#11 contact, and unrelated seed37 center departures later outside
the original s1500 canary carry over. Whole-race global arm still
separate; no desktop change.

## All-on native qualification: reject promotion
Eight-lap seed181: 24/24 finishers (A4 23/shipped 24), #2 925.35s
(A4 DNF at 545.50s/shipped 970.10s), #14 783.75s (A4 779.30s /
shipped 978.35s). Final wave flag 925.35s. Active pace 153.38 km/h
vs shipped 156.86, active sampled deep exits 1,349 vs A4 1,509 vs
shipped 4,173. Genuine sustained passes in the common late measurement
window 4 vs A4 2/shipped 11. These are not a complete pit-stop count.

Force gate fails unambiguously. From t516 to final flag, active-active
contacts: wave 9 events, 77,477N·s / max 278,026N; A4 7, 32,098N·s;
shipped 2, 3,888N·s. Mixed active/finished and cooldown-only categories
remain separately logged in wave-late-summary.txt. No #1/#2 contact
reappears in global candidate, but five new active contacts between
t658.49 and t661.08 at s3180–3277 are a multi-car compressed braking
wave and dominate safety regression. Earliest new active contact in the
common late window is #8/#12 at t589.62/s189.6. Current wave gate
evaluates the latched lead, not the full multi-car future lane allocation.

Keep the platform on shipped code. A validated local intervention did
not qualify the underlying A4 pack-level behavior. Do not hide this by
reporting only rescued finishers, disappearance of the old target pair,
changed late flags, or faster completion. No packaged executable, main
commit or shortcut was modified.
