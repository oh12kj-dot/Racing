# TASK-4-8 Stage B contract (2026-10-01)

B1 below is frozen and implemented: discrete signal transport and read-only
telemetry only. B2 is DESIGN CHANGE REQUIRED, NOT FROZEN, NOT IMPLEMENTED.
Stage C 24-car/60-minute acceptance remains unexecuted. B1 cannot satisfy yielding
or TASK-4-8 acceptance. Requested design model: gpt-6.1-sol, medium; actual runtime
model/effort metadata was unavailable, so no independently verified identity claim.

## B1: frozen signal transport

Allowed changes: new `crates/sim-driver/src/blue_flag.rs`, `sim-driver/src/lib.rs`
exports, `sim-driver/src/driver.rs` observation/update/read-only getter wiring,
`sim-core/src/world.rs`, focused `sim-driver/tests/driver.rs` call-site updates
and signal tests, new `sim-core/tests/blue_flag_transport.rs`, and this document.
Other existing DriverObservation literals may receive only the new fields with
neutral values. No Decision/Planner/Controller behavior, physics, model, RNG,
traffic selection, race-authority, LapTimer or Cargo dependency changes.
App production wiring belongs to B2; B1 integration uses test orchestration.

Driver owns public `BlueFlagSignal { passer: u32, episode: u64, issue_tick: u64,
valid_tick: u64 }` (Copy/Debug/PartialEq/Eq), `BlueFlagStatus` and transport state.
`valid_tick` is the one simulation tick for which this refresh is valid, not an
expiry duration. A refresh never changes passer, episode or issue_tick.
Add `DriverObservation::{sim_tick: u64, blue_flag: Option<BlueFlagSignal>}`.
Add read-only `Driver::blue_flag_status() -> BlueFlagStatus`; status contains the
current identity, optional perceived identity and one reason:
`None`, `PendingPerception`, `AwaitingBehavior`, `Expired`, `Invalidated`,
`InvalidSignal`. B1 never publishes Yielding/Completed/Compliance.

World owns one optional signal per vehicle, initialized None on spawn. Public
`World::set_blue_flags(&[Option<BlueFlagSignal>]) -> Result<(), BlueFlagInputError>`
replaces the whole batch, validating before assignment: exact vehicle count,
passer in range and not self, episode nonzero, issue_tick <= valid_tick, and
valid_tick == World::sim_tick(). Failed validation clears the whole stored batch
and returns a distinguishing count/index/identity/tick error. No partial writes.
World passes its current sim_tick and stored signal to each observation; Driver
treats stale stored signals as expired/absent, never as fresh input. This retains
the distinction between explicit None invalidation and missing-refresh expiry.
Manual overrides do not freeze validity: the next
Driver invocation compares absolute sim_tick and expires missed refreshes.

App/test translation order: observe physical boundary n, update RaceTiming and
Stage A authority with the same boundary identity, translate each car-indexed
flag to Driver signal (checked usize-to-u32 conversion), set valid_tick to
World::sim_tick() for the *next Driver decision*, set the batch, then step World.
Authority issue_tick stays in its original simulation-boundary clock; callers
must use the same simulation clock (never World::tick(), which is physics ticks).
On authority update/reanchor error or eligibility loss supply the whole None
batch immediately. Core production code imports no sim-race types.

Transport delays appearance by d=ceil(model.reaction_time/SIM_DT) ticks, with
no noise and no RNG. Bounded queue capacity d+1; push one current sample per
strictly consecutive Driver tick. Prehistory is None: do not use the existing
Perception startup min-index behavior, which would expose a new signal early.
At n, return the sample from n-d only when its (passer,episode,issue_tick)
identity equals the fresh valid identity at n. Historical valid_tick is not
required to equal n; current refresh validates continued authority. Same episode
refreshes retain queue age; replacement starts a fresh d-tick appearance delay.
At d=0 valid current signal is perceived immediately.

None, stale/future valid_tick, zero episode, self/out-of-range identity supplied
through World, changed issue_tick within an episode, decreasing episode, or
non-increasing/skipped Driver sim_tick cancels queued identity immediately.
For direct Driver callers check fields possible without a World car-count input;
World remains responsible for range/self validation. Keep a per-Driver highest
episode watermark: after a cancellation the same episode cannot resurrect;
a fresh strictly larger episode is needed. Ordinary expiry/None and explicit
replacement discard previous queued samples. Disappearance cancellation is an
administrative safety invalidation and bypasses appearance delay; it adds no
undelayed physical traffic observation. On a skipped tick accept fresh current
signal only as the start of a new full-delay queue; stale identity cannot resume.
Reason precedence: invalid input, expiration, invalidation, pending, awaiting
behavior, None. Status is latest-step telemetry, not an accumulating history.

No signal/transport activity affects ControlInput, intent, plan, driver state,
perceived self/gap/traffic, existing buffers, or RNG consumption/order. Existing
Driver update pipeline executes in exactly its existing order. Transport has
its own buffer and reads only discrete signal, tick and fixed delay. Signal-on
and signal-off traces must be bitwise identical in B1, including RNG-sensitive
mistake/precision effects. The added telemetry may differ.

Required checks: d=0, d=12 at 60Hz/reaction_time=.20; full startup delay; retained
identity refresh; None before appearance; missing refresh; replacement; same
episode changed issue; old episode resurrection; skipped/non-increasing tick;
invalid World batch fail-clear; rejected batch followed by corrected batch;
manual override expiry; authority error/reanchor translation clears; S/F wrap
does not affect transport; deterministic replay. A short World closed loop feeds
actual RaceTiming/authority and asserts received identity/delay only. Compare
frozen pre-B1 control/state traces to B1 with None and valid signals using
nonzero error_rate/precision noise; comparing two new-code runs alone cannot
prove regression absence. Run focused crates then workspace tests/fmt/clippy.
No specialist re-review is needed for routine B1 transport after these checks;
any behavior or data-semantics expansion leaves this freeze.

## B1 implementation evidence

Implemented Driver-owned signal/status and bounded delayed transport, independent
of the existing AI pipeline. World validates/replaces complete batches and passes
the current simulation clock; core imports no race-authority types. Four new
transport unit tests and four World integration tests cover delay, replacement,
stale invalidation, batch fail-clear, overrides and actual authority translation.

Before transport edits, HEAD `8d49779` produced the 600-tick Aoyama two-car
control/state trace hash `9ac0a1b58ed05100` (FNV-1a over documented Debug
snapshots; error_rate=1, consistency=.5, remaining balanced model, seed8497).
Final no-signal and refreshed-signal runs reproduce that same hash, including
vehicle state, coordinates/laps, inputs, intents/plans, perceived self/traffic,
Driver state and gap. This is a frozen same-toolchain regression fixture,
not a portable binary hash or proof of all possible scenarios.

Real World/RaceTiming/authority transport fixture: synthetic radius60m circle,
nonzero S/F=.3, gt_proto_a, seeds7/8, reaction_time=.20. Hold the target until
authority issuance then resume its Driver. Perceived episode2 appears at
tick1687 from issue1675, exactly12 ticks later; None immediately invalidates.
Initial physical projection moved the held target approximately9.2e-11m
backward. A single explicit reanchor at tick1 reconciles that boundary before
lapping; A's exact reverse-highwater comparisons remain unchanged. This test
does not establish production handling of microscopic retreat, yielding,
contact safety or compliance. Two diagnostic failed fixtures remain in local
`target/blue-flag-b1-fixture-diagnostic.log` and
`target/blue-flag-b1-held-fixture-diagnostic.log`; they are ignored artifacts.

No Decision/Planner/Controller behavior or production authority orchestration
was added. Next is the B2 feasibility package below, not a long-gate run.
Workspace release suite: 312 passed, zero failed, 94 ignored, logged in
`target/blue-flag-b1-workspace-tests.log`. After a test-only clone lint fix and
strengthened malformed-field checks, release clippy for sim-driver/sim-core
with warnings denied and the focused 12 Driver unit/4 transport integration
tests pass; fmt/diff checks pass. Ignored diagnostics/long gates were not run.

## B2: maneuver candidate and bounded evidence gate

The first bounded observation is complete. See [measured evidence](phase-4-blue-flag-feasibility.md)
and [engineering judgment](phase-4-blue-flag-feasibility-judgment.md).
The current candidate cannot freeze. Immediate transfer of decision ownership
to Avoidance must be distinguished from instantaneous zero lateral motion:
nonzero current gradient cannot vanish while preserving C1/C2. A reserved
forward-settling continuation is the next bounded design question. The wording
below describes unresolved candidate requirements, not permission to implement.

The present APIs cannot enforce complete priority. `planner.rs` ignores target
changes while OffsetPath is incomplete, preserving C2 continuity. Selecting a
Scenario target when speed-only Avoidance becomes active therefore continues
the old BlueFlag lateral path. Instantaneously deleting/restarting that path
would break heading/curvature continuity. This needs an explicit owner-aware,
C2-preserving interruption design before behavior implementation. Avoidance
owns the entire maneuver, including speed-only requests; preserve its existing
Scenario fallback for ordinary non-BlueFlag paths. BlueFlag owns transition,
hold and checked return; Scenario applies after checked release. No inactive
BlueFlag case may change the old Planner branch or consume RNG.

Existing traffic is insufficient evidence of a clear maneuver: core windows
are forward750/rear50m and caps12/4 (`sim-core/src/traffic.rs`); perception keeps
only forward4/rear2 with rear20m (`perception.rs`). B2 must add a *separate*, full,
bounded all-car delayed snapshot with explicit completeness and exact sampled
tick, excluding self by ID. It must not broaden/noise/reorder existing avoidance
perception. Cap at fixed race car count with rejection/deferral on missing,
duplicate, invalid or overflow coverage. Use no new RNG. A delayed snapshot
and prediction are not proof against arbitrary future steering/acceleration;
the frozen B2 must specify its prediction assumptions, reachable uncertainty,
revalidation and fallback, rather than calling nominal extrapolation a guarantee.

Numerical anchors available from code, not successful race outcomes:

- Reuse exact `offset_transition_length` (3 fixed iterations): heading addition
  <=.15rad, longitudinal bound9.81m/s2, lateral fraction.6, length floor10m,
  preview2.5*(3+(.45+reaction_time)*v_peak). Never replace with an arbitrary
  short lateral move. At v=50m/s and reaction_time=.20, even the unaccelerated
  preview term is 88.75m for *each* move; Stage A synthetic approach100m is not
  evidence of an adequate production maneuver window.
- Candidate projected body clearance is summed yaw-projected half widths +1m;
  corridor margin is yaw-projected ego half width +1m. These reuse avoidance's
  1m lateral margin. Return longitudinal clearance is summed projected half
  lengths +10m, reusing avoidance's rear margin. Longitudinal following stays
  >= existing6m and existing F-1/wake braking constraints.
- Use existing5m spatial geometry cadence plus exact station/extremum/endpoints
  for both transition curves, hold and return. Sampling alone is not a proof
  between samples: bound interpolation or conservatively reject intervals.
  Require 1-kappa*offset >=.5, the existing offset curvature denominator floor;
  do not hide a violation through the floor. Evaluate full path curvature and
  existing envelope/heading limits rather than invent a constant curvature cutoff.
- Side candidates are the nearest offsets clearing the pass corridor on left
  and right; smallest absolute displacement wins, exact tie chooses +t (left,
  matching existing avoidance tie). Latch chosen side/identity through return;
  losing feasibility defers/interrupts rather than switching sides opportunistically.

Speed reduction is prohibited before *perceived achieved* lateral separation
from the passer body/pass corridor (not merely target/path completion). Speed
cap must be min-composed after existing Following, F-1, wake and envelope limits,
with a finite ramp that existing deliverable braking/pedal-rate constraints can
follow. Cancellation is not permission for an unchecked merge: hold safely and
use checked return, with safety/avoidance precedence. Hold has no blind timeout
that initiates return; explicit blocked-return telemetry/exposure is required.
Authority completion alone is insufficient: require fresh perceived passer
ahead by projected half lengths +10m, lateral/traffic return clearance and
feasible remaining geometry. Check every tick; stale coverage forbids initiating
new lateral movement or intentional speed reduction.

Before freezing B2 run only this bounded, read-only feasibility package:
normal Aoyama/gt_proto_a geometry at all trajectory stations and5m samples,
speeds20/35/50m/s, reaction_time .15/.20/.35, both candidate sides. Report
transition lengths, corridor/curvature/headroom and contiguous forward windows
for outward+hold+return, including signed-distance half-lap bound. Separately
evaluate C2 Hermite handover from existing path position/first/second derivatives
to a safe hold/avoidance path with existing limits; report if braking-only
avoidance can safely stop lateral progression without an instantaneous jump.
This is an algebra/geometry observation, not a race-success search. Preserve
failed/empty-window evidence. Do not tune seeds or relax geometry margins.

Then preregister *one* B2 contract: production authority approach/retention/
release/max-progress values, speed fraction/ramp, bounded hold prediction and
compliance opportunity duration/count must be derived from that measured
feasibility/kinematics. None of these production values is frozen here. If no
safe windows or C2 interruption exist, report the design change required;
transport success cannot authorize a speculative maneuver patch.

## B2 acceptance preregistration (before tuning or implementation)

Freeze fixture hashes, vehicle/model/config hashes, seeds, exact starting
positions and authority clock wiring before closed-loop runs. At minimum:
ordinary two-car genuine lapping; occupied yield lane; speed-only avoidance
during outward transition; lateral hazard during hold; blocked return; unsuitable
geometry; two candidate passers; S/F wrap; stale/replaced signal; repeated runs;
flag-free baseline. Keep each bounded to120 simulated seconds (no automatic
rerun with another seed). Use default wake/avoidance. Trace at240Hz physical
boundary for contact/containment/recovery, 60Hz for signal/status/intent/plan.

An opportunity is an uninterrupted interval satisfying the frozen full geometry,
traffic, valid perception and absence-of-Avoidance predicates for the entire
required outward/hold/return reservation. Preregister its minimum duration from
the feasibility package, not from eventual observed success. Count issuance,
perceived eligibility, deferrals by reason, opportunity, initiation, separation,
authority completion, return completion, missed opportunity and cancellation
separately; no suitable opportunity means DEFERRED, never compliance PASS.
Positive fixture must expose and complete >=1 genuine eligible episode and
checked return; blocked fixtures must exercise their named deferral/interruption.
Stop at contact involving either participant from issue through return,
nonfinite state, recovery/teleport or containment failure. Preserve evidence.
Bitwise no-signal and repeated-run trace checks are required. One bounded
independent Sol review is required for final B2 owner-aware interruption/traffic
safety behavior after root verification, because this changes high-impact
collision-avoidance boundaries. Stage C follows only after B2 acceptance and
its own full preregistration; no long-gate claim follows from B1/B2 tests.
