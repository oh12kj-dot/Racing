# Clean retained Eye stopping corridor

Production runtime commit 00623be5, installed baseline 19a33805, exact
candidate DLL SHA256 B2C0FC9118DCAB4421DEBE3680B23261F6AE13131E8C78D10801FF5C5BCB285F.
No feature env toggle or validation station/seed/car selector. Diagnostics
are in two separate worktrees and never linked to this proposed DLL.

After stock Eye is already latched, yes standing for 24 consecutive
fresh observed snapshots, and the existing bumper cap would hold a
near stationary ego, evaluate a smooth body-aware inward route and a
stop continuation. Reject invalid stale samples, steering, track edge,
peers or uncertainty. Initial full scan fixed .25m grid, at most 33
points per attempt with .5s per car retry; after admission each tick
has at most 11 checks contained in 2m rolling stopping tube and up to
24 relevant peers, with overflow denying. Race Control unchanged.
Existing centerline Eye returns only once measured Beside clearance is
present at the completion of the turn; a changed route drops to a stop,
not a lateral teleport. Existing cap min arbitration and ordinary
following, safety hard bounds, retirement, REJOIN and pit continue;
this route never commands pit mode nor grants permission to pass a car
that has not been detected as a stopped flagged body.
The appearance of an eligible route and exact post-trigger traces do
not imply all real incidents can be prevented.

Measured CPU dense release tests (24 vehicles' own scans against 23
perceived peers each, all passing so no early exits): rolling p50=.193ms,
p95=.304ms and max=.411; full synchronized once-per-30 admission
p50=.900ms, p95=.986ms, max=1.003ms over 160 batches. 19 standard hazard
tests passed. Several ongoing qualification runs do not use this CPU
test implementation or symbols (cfg test only).

Commands from clean worktree, using the supplied official shared probe:
  cargo build --release -p sim-ffi
  cargo test --release -p sim-driver --lib decision::hazard
  cargo test --release -p sim-driver --lib eye_crawl_dense_stopping_tube_cpu -- --ignored --nocapture
  python ../stall-queue-entitlement-20261212/wave-replay-exclude-withdrawn.py ../../dist/RaceSpectator-queue-review-20261212/RaceSpectator 1 production-5-1.csv retirement-eye-production.dll 5 1000
  repeat for 8x37, 8x1812594824 and exact installed stock using RACING_PAIR_START_AT_SEC 650 for late output

## Completed validation
- Clean 24x5 seed1 native prefix 136,637 rows identical, first change
  t284.70 #6. The same #4 remains solid until t338.35. #6 crosses 10m/s
  t292.80 instead of 342.55; t300,310,320 the running field exceeding
  10m/s is 0->6,11,15 respectively. Clean source solver-only mirror has
  57,648/57,648 ABI parity with the actual candidate at t270--390 and
  zero actual >1N force entries in the changed t284.70--370 segment.
- Full exact stock 5x1 (installed 53BA hash) vs production DLL:
  final t800.60 ->705.30, 15->14 actual finishes/9->10 DNFs, 0 pit
  visits both, Setup completed markers 3->2. The same nine original
  timeouts and withdrawals are unchanged. For the 14 common finishers
  median finish 41.03s earlier, 13 faster; #14 7.55s slower.
  Newly beached #8 is an isolated ordinary-speed lap-4 spin around
  t466.75--473 and then stranded t518.25; central yaw grows at full
  ordinary race speed when no checked low-speed detour is active. The
  whole #8 diagnostic t455--525 has 33,648/33,648 ABI parity and zero
  true peer contact for #8 (and none for anyone t465--475). At the same
  station/lap, installed #8 shows the near-identical initial coasting
  yaw loss and reaches ~1.05rad at s174 before managing to remain on
  course; the candidate exceeds the line and its generic gravel recovery
  never returns. This is nonlocal variation after the earlier queue is
  released; it is not mechanically caused by a low-speed route entering
  a hazard. Do not imply this is a proof ordinary handling is good, or
  ignore the additional DNF when considering deployment.
- Clean independent 8x1812594824: 89,640/89,640 replay samples equal and
  terminal JSON byte-equivalent at t836.70. 24 finishes, 24 valid
  mandatory stops, pass markers 7 both.
- Clean independent 8x37: 112,920/112,920 replay samples equal and whole
  terminal equal at t885.20, 24 finishes, all stop once, pass markers 8.
- Final decision remains with primary rollout. Neither the main source
  nor shortcut was changed.

Native compact C ABI 1-step ABBA timings (no CSV or pose polling in
timed interval) seed1 warm around detour:
  stock p95 2.137/2.172ms, candidate p95 2.201/1.956ms;
  max stock 2.317/2.300ms, candidate 2.326/2.228ms.
After t291 diverged running states, field-level p95 stock 2.018/2.032ms
vs candidate 3.476/3.254ms; in this region the parked stock field is
doing less work than the progressively released field, and the direct
stationary path scans have already relinquished #6. Don't advertise
zero extra whole-race simulation work or assume render timing was
measured. This package's stutter risk should be separately observed
in Windows app; tested budgets here refer only to native sim steps.

Additional no-detour seed37 t15--45 native ABBA, early ordinary race:
stock first/reverse measured p95 5.636/3.792ms then 9.445/7.248ms;
candidate pair 4.046/3.918ms then 7.500/8.623ms. Native background
timing varies substantially with host load; no systematic matched
early slowdown apparent, not a rendered frame-time benchmark.
