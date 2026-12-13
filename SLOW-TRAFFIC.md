# Low-speed visible queue diagnosis (deployed stock, no behavior changes)

Direct workshop command: RACING_LOW_TRACE=1 with the isolated lowtrace.dll (observer-only)
on the scoreboard or wheel-fit-finish release SimAssets. The observer emits:
- FLAG: tick, car id, active on-track REJOIN incident, retired hazard bit, true station/t.
- LOW: tick, car id, perceived station/t/speed, local yellow, near-hazard cap, queue cap,
  nominal profile, combined cap, existing engagement decision, and flagged neighbors.
Car IDs in raw logs are zero based, UI names one based. At green tick 120, time is
(tick - 120) / 60. Exact deployed calibration is queue-only post-winner 62f3a16b.

Seed37 t207.4s: #2 is an active on-track REJOIN (not retired) at measured s352.016m.
It has no perceived lead. #6 and #8 both have local yellow true, a combined 10.000m/s
cap despite nominal 57–59m/s profile, and engagement suppressed. #8 has 10.131m/s
queue cap and a direct flagged hazard ~31.84m ahead. #2's on-track incident is flagged
continuously from 196.8 to at least 217.0s, traversing 283→440m rather than stopping.
#2 yaw in t204–217s oscillates −0.433…+0.440 rad, ~2.0s period; total median |d yaw/dt|
is 0.985 rad/s and the longest true tangent alignment within ±15° is 0.45s.
The production rejoin exit requires 1s alignment; observer shows why it stays flagged.
Do not bypass or attenuate local yellow around this moving but substantially weaving car.

Separately at seed1 t313.7s or t124.9s, the apparent low-speed race queue snapshots
are not lasting committed-pass opportunities. In the first, the next car #24 slows
to 3.28m/s in earlier incident traffic, then accelerates to 26.10m/s by t315 and
pulls away. In the second, #22 is in braking/corner-exit motion and its gap to #24
increases from ~8m to ~25m by t130 as both accelerate. Do not trigger solely by
low ego speed, current side room or the instantaneous speed of the lead.

Higher speed shadow preserved baseline prefixes byte-for-byte in seeds 1 and 37 through
130s and remained non-actuating. Calibrated branch evaluated 312 direction/tick samples,
not independent overtakes: 131 fail emergency lead braking, 159 lack full clearance,
22 lack transition time, 0 reach an actuation gate. Do not treat this as released racing AI.

Seed4 t401.6 exactly: #14 active on-track REJOIN at s927.395 (not retired), own yaw
−0.431…+0.439rad in t396–408 (~2s period; longest ±15deg 0.45s).
#7/#12 local yellow true with caps 14.368/14.514m/s (51.7/52.3km/h), nominal profile
70.53/71.45m/s, engagement suppressed. #14 has no relevant hazard within its local
forward zone, another flag #2 behind by >600m. Baseline #14 on-track incident is
continuous sampled t315.2–409.0 (94.0s). #7/#12 sampled <=75km/h local yellow +11.2/+11.0s.
Seed1 t313.6–313.8: #20 rejoining in adjacent lateral near-front area (~6–7m ahead),
both cited #17/#24 explicitly local-yellow suppressed. No qualifying ordinary flank.

Exact root align1 rejoin damping, seed37 diagnostic replay: first changed row is
#2 at 200.15s, after the same REJOIN began and was flagged at 196.8s.
Last active flag sample is 201.4s vs at least 217.0s stock. At t207.0, #2/#6/#8
advance at 149.38/129.09/128.29km/h vs 35.18/35.62/35.54. Root applied only
on-asphalt damped steering, not any changes to yellow criteria.
Physical contact logger found 13 genuine car/car episodes, 22,340.54N·s integrated
penalty contact, same in both before 200.15s, and zero after t200.15 through 217.05s.
Both observer/force builds are byte-identical for all physics rows in their matching
variants; this is a direct causal local validation, not release approval.

Seed4 align1 observer through 412.05s: first different car #2 at 280.85s, long before
the baseline #14 incident. Candidate does not flag #14 in this observed prefix, and
neither #7 nor #12 logs the slow local-yellow segment in the corresponding time
window. This is a downstream field change, not a controlled #14 realignment result.
Whole prefix 20 Hz geometric touch episodes 25→23; within the late t390–412 window
1→2 on different pairs/sectors. Do not equate those geometric boxes with engine
contact or treat the seed4 changes as proof of equal contact for the specific case.
