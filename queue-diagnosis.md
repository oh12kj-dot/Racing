# Close-follow queue root cause and release evidence

Do not treat a lower speed by itself as an overtaking opportunity. The installed
24-car Aoyama 5-lap session was reproduced with the real FFI setup and matched
against the installed physics traces. Distinct failure mechanisms:

- Local yellow: a moving rejoining car can yaw alternately about ±0.43 rad
  every ~2 s, so it never accrues the required one second of alignment.
  Seed 37 t207.4 following speed 35.5 km/h, hazard cap 10 m/s, and overtaking
  suppressed. Seed 4 #14 flag spanned 94 seconds; #7/#12 slowed to about 52 km/h.
  Passing against yellow is not a repair. Early and late yaw damping narrowed
  congestion locally but introduced new incidents in matched full races;
  no recovery steering change has been published.
- Green: in seed 4 lap 4 t373–381 near s3680–3770, #20 had >120 m clear ahead,
  no local yellow, and no flagged car within 1.1 km. Exact observer showed the
  engagement release speed cap repeatedly selected #15 on the return side
  using |ds|, even after it fell entirely behind. It was not the original
  opponent (#17); the lateral path was still in motion and not accepting a
  return. At t376.0 #15 was 5.68 m back, still getting farther (13.68 vs
  14.84 m/s). #20 was being kept near the 15 m/s floor. #17 and multiple other
  cars queued between about 45 and 55 km/h. This is not a normal speed limit
  or an empty yellows argument.
- A stationary transverse obstacle is a different cause. Independent 240 Hz
  wrench probes confirm a scoped anticipatory brake can eliminate specific
  real force incidents, but broader changes can trap a car in a neighboring
  recovery or move collisions/off-track behavior downstream (see
  ../pass-reach-20261212/DOWNSTREAM-CASCADE.md). No guard has been published.

Controlled green comparison (same initial state/trajectory until t375.85):
- V1 skips only a signed rear car with separate projected footprints and
  nonpositive closure, retains the existing checked return. Improves sector
  time but adds a new #19/#21 downstream contact; rejected.
- V2 retains that check and ramps the pace cap progressively with rear
  separation. #20 clears 3850m at 380.40 vs 382.40. #17 slow queue 7.55 to
  5.05 s; #19 7.20 to 4.40; #24 6.95 to 4.15. Identical actual contact
  episodes and forces through t402.05, no new contact in that window.
  This is targeted validation only. Full ungated holdouts in progress.
- V3 further limits that action to a clear, straight sector, body fully
  on asphalt, no in-path vehicle ahead, original path still moving.
  Full ungated holdouts in progress. Gate: same or stronger completions,
  no new serious force/offs, materially lower queue in the reproduced
  case. Do not deploy merely because the local fixture improves.
- The desktop release for 5/8-lap selection contains none of these queue
  prototypes. Use same published setup and preserve every other asset if
  promoting a subsequently qualified DLL.
