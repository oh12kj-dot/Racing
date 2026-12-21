# Native-eye evidence: join the actual route decision to the final command

Scope: source-level review of pinned 307764ad; ROAD dry 5L instrumentation.
This document is not a behavior patch, new runtime evidence or a basis to call all
low-speed ROAD/GT3/F1 cases resolved. Line references below are to the isolated
diagnostic worktree, where previously-added gated lines can shift released line numbers.

## Concrete capture gaps and interpretation

1. The current native.csv labels `hard_v` and `hard_car` come from `d.safe_bound()`
   (road_native_eye.rs:171, 224+). This reports `interaction.v_safe`, not the
   final pedal override's `min(interaction.v_safe, overlap_abort_cap)`.
   `driver.rs:2110–2123` computes the latter using updated engagement state and
   applies it only when overlap tracking is active and there is no rejoin, pit or
   retire command. `hard_bound_for_tests()` (`driver.rs:3104–3108`) exposes that
   distinct numeric value even when the final enforcement gate is closed.
   An infinite CSV `hard_v` does NOT establish that the late hard-pedal cap was
   infinite or that the after-controller pedals were unmodified. Use distinct
   `interaction_safe_mps`, `interaction_safe_car`, `overlap_abort_mps`,
   `final_hard_mps`, `final_hard_enforced` and before/after pedal values.
2. One eye sample does not correspond to one already shared route representation.
   `driver.rs:834–870` bases `committed_offset` on the previous Plan and can extend
   the GT3 column before assessment. `:1050–1118` gives that path to Interaction
   and the solo line to peer projection. `:1186–1204` can clear lead (not v_safe)
   in Attack/Alongside; that is distinct from any test-only overrides.
   `:1334–1345` independently supplies `planner.lateral_path()` to engagement.
   The later motion plan `:1980–1994` receives the previous Interaction and a
   final offset/intent; `:2050–2093` can constrain tracker bounds again without
   changing the nominal path curvature seen by the braking profile.
   Compare tested and chosen paths; do not label every difference a bug. An
   intentional procedurally governed override must be distinguished from a
   stale green-flag checker. Record assessed path immediately where it is
   evaluated, not by re-running a fresh mutable assessment after the decision.
3. Existing rows log `Driver::last_input` (final driver input) and the vehicle
   state `last_input` (last substep), plus a tracker probe when that path is being
   evaluated. They do not show what actually **changed** those final controls:
   the controller result at `driver.rs:2082–2093` is additionally overridden by
   flags, overlap safety, green prep and front lock (`:2094–2145`); REJOIN and
   pit/flag-eye steering (`:2146–2247`); and pit limiter/hold and test cap
   (`:2248–2293`). `PedalRestrictions` is last-change attribution, not the full
   chain. Steering's last owner may be PitBay, PitBypass, Eye/Retire, Rejoin or
   PitBoxHold even when a normal path is present. In `world.rs:2126`, explicit
   harness overrides can discard a produced driver result; the selected command
   is held through four substeps (`world.rs:2147–2151`). That should not occur in
   these authentic witnesses, but this difference must be explicit in the
   trace and never inferred from matching numerical commands.

## Minimal read-only instrumentation design

Use existing off-default `road-native-diag` gate; no policy changes, no extra
assessment or RNG draws, no allocation in unselected rows. Per driver, capture
a small fixed-size tuple even on the worker slot (single writer per driver);
emit selected cases from the example afterward. Remove correctly formed gated
observations and compare default source byte-for-byte before building, then
compare exact all-car fingerprints in authentic native witnesses before
interpreting extra columns. Do not retrofit or silently rename archived CSVs:
new `route_epoch.csv` schema version 1 can classify both old and new witnesses.

- Identity: join `seed,world_raw_post,driver_id,decision_tick,perception_sample_tick,
  stabilise_sample_tick`. Keep delayed eyes separate from actual substep values.
  Add a monotonic **diagnostic-only** `route_revision` to a stored path change and
  stage-local structural keys (path variant/owner and bit-exact path parameters).
  Distinguish `same geometrical shape`, `reservation/owner changed`,
  `nominal path changed` and `bounds clipped same path`. No revision from a
  moving evaluation station or from merely observing a new tick. Equality of a
  start/end/span signature alone is not enough for `Lane`: compare its actual
  geometry key and read-only absolute t/heading/curvature probes at common
  wrapped stations 0/15/30/60 m ahead of the same perceived ego reference.
- Interaction checkpoint: store the exact `committed_offset` given to
  `assess_with_fix`, view mode (fresh/fallback/complete + sample age), lead actor
  and v_safe actor before/after suppressing lead, hard cap inputs, projection kind
  (peer solo predictive, crossing/no positive closing, actual occupied current
  route, or procedural exception). Use sample results already calculated at
  decision sites if capturing projection branch; do not call the predictor again.
- Planner/controller checkpoint: capture engagement phase/opponent, retain vs
  return verdict, selected plan owner and target before/after clamping, the
  winning braking station/distance/curvature and operative tracking bounds;
  record actual (short-lookahead) controller track reference, mode (nominal
  tracker vs clamped pure pursuit), and its full pre-override controls immediately
  at `driver.rs:2082–2093`. Existing probe columns alone are not this checkpoint.
- Final checkpoint: small fixed array/bitset of reached stages and changed fields:
  flag, overlap, green prep, front lock, rejoin, bay/bypass, eye, limiter, hold,
  test-cap. Record distinct final hard speed and applied flag (not just finite),
  last steer owner and final drivers/wheels inputs. Add world authority only if
  instrumenting `sim-core`; for this isolated witness mark that the authentic
  driver output is never externally overridden and prove this via entry API and
  selected runtime tuple. Tag final substep index and control hold interval
  whenever comparing actual wheel torque to 60 Hz decisions.

## Acceptance proof and next change order

- Witness default/diagnostic capture must have identical state bits on seeds 42
  and 66231. For 2 known ROAD active Abort cap bindings, distinguish old rival's
  tactical identity, current return blocker and actual nose/rear conflict.
- Positive controls: 3 native completed ROAD passes and same-lane slow hairpin;
  add F1 same-column braking vs separating adjacent car and GT3 dry/wet clear
  vs occupied legal slot. Check procedural overrides as valid caps; avoid treating
  pit/rejoin steering as stale route. A finite but nonapplied cap is not causal.
- Before any runtime fix, identify first tick where stale route/cap claims
  conflict and compare matched sample age + path. Baseline and intervention
  must verify all winning paths and hold/recovery, not just disappearances of
  one cap; reject phantom braking, queue spill and loss of clean attack choices.
  Occasional natural contact/spin is expected and is not counted as failure
  by itself. No candidate integrated in this checkpoint.
