# TASK-4-8 B2 feasibility observation

Preregistered before execution on HEAD `7a57e10` (2026-10-01).
This is a read-only geometry/algebra diagnostic, not a maneuver implementation
or an acceptance test. Production behavior and all existing gates stay fixed.

Use actual Aoyama/gt_proto_a assets and the production line construction:
2m requested stations, Corridor safety .15m, Trajectory::reference, and the
actual PerformanceEnvelope. Use private production offset_transition_length
through a cfg(test)-only diagnostic; do not copy the length formula.

Starting locations are the union of every actual trajectory station and every
5m coordinate. Configurations: speed20/35/50m/s, reaction .15/.20/.35s, left/right.
For yaw=0, the necessary separation is vehicle width+1m. Outward/return length
is calculated from that displacement. Hold length=0 is an explicitly optimistic
lower bound, not a finite passing/hold reservation. Scan both paths at <=5m,
every crossed trajectory station, endpoints and quintic derivative extrema.
Report corridor headroom (body half-width+1m), denominator >=.5, heading addition
<=.15rad, and |curvature|*speed² <=.95*actual bank/grip lateral envelope.
Report failure counts, minima/maxima, and contiguous sampled start windows.
Between-sample safety and traffic/yaw uncertainty remain NOT VERIFIED; even
sampled survivors cannot be promoted to safe opportunities.

Handover: at outward phases .25/.50/.75, fit a normalized quintic Hermite
polynomial over one original transition length. Match initial offset/first/
second derivative and finish at the same offset with zero first/second
derivatives (constant hold). Scan 1001 evenly spaced u values, plus endpoints.
Report C2 endpoint residuals, offset excursion, maximum gradient/curvature
addition and positive/negative longitudinal derivative. A nonzero initial
gradient cannot become zero instantaneously while preserving C1, so any
strict immediate lateral-stop claim must fail. This candidate is observation
only: its polynomial extrema/road placement/traffic safety are not certified.

Diagnostic success means finite, internally consistent complete observations,
not positive feasibility. Preserve zero windows and counterexamples. No seed,
threshold, width, transition length or asset tuning follows from this run.
Source/asset SHA256 and full raw output identity accompany the results.

After observation, send the bounded evidence to Sol for one B2 design judgment:
whether the current safety/priority requirements admit an implementable contract
or require a concrete design change. Do not implement unfrozen B2 behavior.

## Result and evidence

The explicit release diagnostic completed: 2,897 starts x18 configurations
(52,146 raw rows), and54 Hermite handovers. Geometry used requested production
assets/line, not the older test helper's .20m corridor safety. Transition lengths
are69.397–154.317m each. Sampled survivors range407–1,972 per configuration;
negative headroom reaches approximately-2.602m. These are optimistic necessary
screens. Category failures overlap; sampled-start spans are not certified road
reservations. Actual banking is used in the reported envelope ratios, while
Planner uses bank0/sign1; the separate Planner-compatible comparison remains open.

The C2 endpoint residuals are near roundoff. Measured additional excursion is
.368–1.130m and all same-offset endpoint candidates reverse derivative sign.
This establishes a counterexample to instantaneous lateral-stop/C2 compatibility,
not the impossibility of every forward settling continuation.

Final heading uses the exact Controller composition
`atan(tan(reference_heading)+offset_derivative)-reference_heading`.
Contiguous spans count only intervals whose two adjacent starts survived.
The earlier diagnostic metrics remain in local ignored `*-first-observation`
files. Final summary, handover and raw files match SHA256 on repeat execution.

- [Summary](evidence/blue-flag-b2-feasibility/summary.txt)
- [Handover observations](evidence/blue-flag-b2-feasibility/handover.csv)
- [Asset/source/output identities](evidence/blue-flag-b2-feasibility/manifest.json)
- Full raw rows: `target/blue-flag-b2-feasibility/raw.csv` (ignored, reproducible).
- [Bounded engineering judgment](phase-4-blue-flag-feasibility-judgment.md)

`cargo test --release -p sim-driver`:21 passed, zero failed,1 ignored diagnostic;
the diagnostic itself was separately executed successfully. Target release clippy
with warnings denied, fmt and diff checks pass. Production behavior changed in
zero files; the only source export change is a cfg(test,serde) module declaration.
No workspace/long-gate acceptance is claimed from this observation.

Result: **DESIGN CHANGE REQUIRED / B2 NOT FROZEN / NOT IMPLEMENTED**.
Next: preregister a bounded forward-settling endpoint/span search, then check
nonreversal, exact polynomial extrema, body containment, unfloored denominator,
heading/curvature and both envelope interpretations. Composed geometry intervals
need conservative bounds or rejection. Traffic/finite hold remain later gates.
