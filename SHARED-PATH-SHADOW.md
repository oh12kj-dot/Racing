# Time-aligned path/stopping contract (shadow only)

Based on 6438eef8. No pedals, planned paths or existing hard protective decisions change. No desktop change or candidate for release.

## Existing decision inconsistency
- Launch S8/S9 constructs a band between peer current lateral t and the nominal line at its *current distance*. Optional Y1 adds instantaneous relative lateral velocity but not a same-time Frenet trajectory or oriented extents. The deployed local coast fallback treats a very particular symptom.
- Main interaction constructs a meeting using constant relative longitudinal speed, predicts both at that one time, and classifies in-path using a peer course-reference continuation and current-body test separately. A peer not in path yet can be lost before a real braking-zone merge.
- A historical example has an observable unaccepted 212.3km/h predictive speed bound while the follower is at244.7, 20.3m adjusted bumper gap, then normal in-path braking begins after the gap falls to10.8m. Three pedal/horizon variations failed actual contiguous solver force; not production candidates.

## Shared model implemented
- path_reserve::assess validates common-time relative position, dimensions, braking envelope and finite data. It tests longitudinal and lateral swept overlap simultaneously, including between fixed samples, and tracks required differential stopping reserve. No car ID, rank, whole-race phase or track location in the assessment.
- Provenance explicitly separates a committed footprint, bounded observations, and a test-only archive oracle. Logger shows whether own selected path is available; no opponent private plan is used.
- PathCtx::reserve_shadow advances both from ordinary delayed observations and public track profile with deliverable deceleration bounds. A pair's common-reference peer branch and observed-lane continuation are separately coherent; agreement is required for useful warning, disagreement is Unknown/Uncertain, incomplete traffic is Invalid. We do not let either uncertainty or nominal branch disagreement override hard collision logic or authorize a new attack.
- SnapshotBuffer requires the exact expected delayed observation; missing/gapped input creates an incomplete view. Caller marks missing peer Invalid. No new actuation on this evidence.

## Evidence so far
- Eight focused tests pass: stable parallel, future convergent brake reserve, established pass, mirror/translation invariance, crossing between samples, incompatible branch observations, invalid timestamp, and an opt-in archive fixture.
- Offline oracle, not causal test: exact published-launch-pattern frames s~300 => Clear; old active #20/#14 archive t600.60–602.55 => Reserve by t601.80.
- Causal exact latest launch seed181, 141 pair observations: one branch alone returns 24 BodyConflict/6 Reserve, despite true parallel launch; two coherent alternatives return 111 Clear/30 Uncertain/0 new risks. s280–345 all Clear. Public ABI outputs byte-identical to stock (3,625 rows through t30.2).
- Causal exact established #22/#19 pass old stock seed4 t52–58: all121 Clear, including 71 when challenger is abreast or ahead. Public ABI records 4,848 byte-exact common rows vs older shipped stock.
- Exact old active #20/#14 causal shadows completed. Both paths first agree on Reserve t601.20, before the existing in-path gate t601.45; five successive observations gave confirmed warning. t601.20 adjusted bumper gap 16.1m; first real solver force t604.317. Two branches across 201 samples: 67 Clear / 2 Uncertain / 41 Reserve / 91 predicted BodyConflict. Both causal shadows match all 11,088 ABI common rows byte-for-byte. Earliest warning is only 0.25s earlier and aligns with actual normal corner brake onset; no prevention claim.

