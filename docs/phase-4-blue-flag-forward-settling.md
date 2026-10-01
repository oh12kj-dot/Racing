# TASK-4-8 B2 forward-settling preregistration

2026-10-01. **DESIGN OBSERVATION ONLY / B2 NOT FROZEN / NOT IMPLEMENTED.**
This document registers one finite test-only experiment before execution. It
replaces neither the previous negative observations nor existing acceptance gates.
No observation was run to select these constants. Requested design assignment:
`gpt-6.1-sol`, Medium; runtime model/effort metadata is unavailable, so this is
not recorded as a runtime-confirmed independent Sol review.

## Question and fixed population

Can a continuation in the current offset-motion direction reach a checked
constant-offset endpoint without offset slope reversal, preserving offset C2 at
handover? Immediate decision ownership transfer does not imply instantaneous
lateral stopping. This experiment does not implement ownership transfer.

Reuse the previous census construction verbatim: actual Aoyama/gt_proto_a assets,
Corridor requested spacing 2m, half vehicle width, safety .15m,
Trajectory::reference, actual PerformanceEnvelope and private production
offset_transition_length. Reuse the union of actual trajectory stations and 5m
starts (previous result 2,897; a changed population is an identity failure).
All 18 configurations remain: v={20,35,50}m/s, reaction={.15,.20,.35}s,
side={−1,+1}; all phases φ={.25,.50,.75} remain. No seed or traffic is used.
Speed is fixed throughout each calculation, grip=1; this is not a speed-evolution,
traffic, road-grip uncertainty or closed-loop proof.

For each start/configuration construct the production outward OffsetPath with
target side*(vehicle width+1m), length L. At unwrapped handover station
S=start+φL read y=dt(S), d=dt1(S), e=dt2(S). Do not filter starts by the first
census's survivors. Check the prefix [start,S] under the same gates separately;
an unsafe prefix cannot become an initiation opportunity through settling.

## Finite search fixed before execution

For every start/configuration/phase enumerate **all 16** pairs, in increasing
span multiplier then endpoint multiplier:

- H/L ∈ {1/4,1/2,1,2}.
- D/(vehicle width+1m) ∈ {1/8,1/4,1/2,1}.
- terminal offset Y=y+side*D; H is measured forward from S.

Do not clamp Y to road bounds or recompute H from the candidate displacement.
No continuous optimizer, extra endpoints, retry span or early exit is permitted.
Require finite positive L,H,D and φL+H < track.length()/2; otherwise preserve
the candidate with `SPAN_INVALID`. Evaluate station coordinates unwrapped and
wrap only at production geometry queries, including the seam. Check terminal
hold geometry on the additional fixed interval [S+H,S+H+5m], at Y with q'=q''=0.
This 5m endpoint probe is a geometry guard, not a finite passing/hold policy or
permission to remain there. Assert the complete prefix/settling/probe span is
less than half a lap; preserve failures rather than truncating it.

If multiple candidates certify, report every candidate and optionally identify
the first by the fixed order. No ranking by observed margin or post-run selection
of search constants. Emit `SEARCH_EXHAUSTED` only after all 16 pairs are accounted
for. If every pair is proven to fail, add `ALL_PROVEN_FAIL`; if any pair is
uncertified and none certifies, add `NO_CERTIFICATE`. Neither establishes
mathematical infeasibility of all forward settling. Report algebra-only and
sampled-screen survivors even when there are no full certificates.

## Polynomial and exact algebra certificate

For u=(s−S)/H∈[0,1], set b=Hd, c=H²e/2, A=Y−y=side*D. The quintic is

```
q(u) = y + b u + c u²
       + (10A−6b−3c)u³ + (−15A+8b+3c)u⁴ + (6A−3b−c)u⁵.
q_s = q_u/H; q_ss = q_uu/H².
```

It matches (y,d,e) initially and (Y,0,0) finally. Use the constant extensions
only after the endpoints; never clamp an interior u or discard the initial e.
Report six separately dimensioned endpoint residuals; the numerical consistency
threshold is 1e−10 for each, not a physical clearance or negative-slope tolerance.
Algebraic endpoint identities, not residual size alone, establish the ideal C2
construction. Floating-point coefficients/evaluation must also be enclosed.

Require side*d>0 and side*q_s≥0 everywhere. A convenient exact sign test is

```
q_u = (1−u)² [ b + (2b+2c)u + (30A−15b−5c)u² ].
```

For that signed quadratic check both endpoints and its vertex if interior.
Use exact rational arithmetic for stored binary64 inputs and coefficients, or
certified root isolation with outward error bounds. A negative lower bound
that cannot be resolved is `ALGEBRA_UNCERTIFIED`, not a tolerance-based pass.
Structural zero at u=1 is allowed. Record coefficient rounding separately;
certify the actually evaluated polynomial as well as the ideal formula.

For exact polynomial extrema evaluate q at endpoints and every real root of
q_u in [0,1], q_s at endpoints and every root of q_uu, and q_ss at endpoints
and every root of q_uuu. Isolate repeated roots too (square-free factorization
plus rational Sturm isolation is sufficient); enclose values on isolating
intervals. Use these enclosures for offset range, slope and second derivative.
An unresolved root interval is uncertified. A 1001-point sample is diagnostic
only. Nonreversal implies q lies between y and Y; independently verify that
invariant and preserve any disagreement as an implementation error.

## Composed geometry gates and interval method

Let T=trajectory.t_at(s), K=trajectory.curvature_at(s),
h=trajectory.heading_offset_at(s), n=1−Kq. Retain the production definitions:

```
t_center = T+q
h_total = atan(tan(h)+q_s)
heading_add = h_total−h
k_production = K/n + q_ss                 (only after proving n≥.5)
a_actual = envelope.max_lat_accel(v, bank(s), 1, sign(k_production))
a_planner = envelope.max_lat_accel(v, 0, 1, 1)
```

Require n≥.5 **without a floor**, |heading_add|≤.15rad, and both
|k_production|v²≤.95*a_actual and ≤.95*a_planner throughout prefix, settling
and endpoint probe. Record both envelope ratios/failure categories separately.
Evaluate sign changes conservatively: when a k interval includes zero, take the
minimum envelope bound over signs −1,0,+1. Keep the envelope's own documented
acceleration floor; it must not hide an invalid geometric denominator.

Do not confuse k_production with q_ss alone or with exact differential curvature
of the world path. It is the entire curvature composition currently used by
Planner. T is Catmull-Rom C1, K/corridor/bank are cached piecewise interpolants,
and h uses the ±1m difference of T. Thus **offset C2 is the claim**, not global
C2 of the reference/world path. At a reference knot check both one-sided
geometry bounds; a preexisting reference second-derivative jump is recorded.
No reference regularity is silently upgraded by the quintic.

Split at all crossed trajectory/corridor stations, the trajectory stations
shifted ±1m for h, track frame interpolation knots, track section knots and
wrap seams. Obtain exact underlying coefficients/tables through cfg(test)-only
accessors if needed; do not infer knots or derivative bounds from 5m sampling.
On each piece, enclose T via cubic Bernstein conversion, K/bounds/bank via
their linear endpoints, and q/q_s/q_ss via exact polynomial bounds. Since
tan(h)=(T(s+1)−T(s−1))/2 by the production definition, interval-bound that
difference directly and apply monotone atan. Use outward-rounded interval
arithmetic for sums, products, division, trigonometry and every branch of the
fixed envelope axle iterations, including min/max/clamp. Do not assume the
envelope is monotone in banking. Unsupported envelope branches are uncertified.

Process each initial knot interval depth-first, left before right; bisect only
at its midpoint. Limits are 12 bisection levels per initial interval and 4096
leaf visits per candidate per gate (including body gates). Stop at that cap and
mark remaining intervals uncertified. These are computation limits, not new
sampling gates. At a boundary threshold require an inclusive certified bound;
numerical uncertainty never receives an epsilon pass. Finite subdivision cannot
be used to claim exact extrema of composed geometry from point evaluations.

## Whole-body containment, with explicit fail-closed boundary

Keep the original necessary center gate against limit_bounds:
t_center−right≥width/2+1m and left−t_center≥width/2+1m.
Also record the yaw-projected rectangle half-span
r_t=length/2*|sin(h_total)|+width/2*|cos(h_total)| and longitudinal half-span
r_s=length/2*|cos(h_total)|+width/2*|sin(h_total)|. Check the conservative
curvilinear box [s−r_s,s+r_s] × [t_center−r_t,t_center+r_t] against the
minimum/maximum bounds over that whole interval, retaining the 1m lateral
clearance. Split its expanded station domain at knots too. This is a stricter
screen; on a curved/banked road it is **not a world swept-body certificate**.

For a full geometry certificate require the complete rigid footprint, not only
four corners at samples. With frame tangent F, lateral B and position C,
X=C+B*(T+q), define E=F*cos(h_total)+B*sin(h_total),
N=−F*sin(h_total)+B*cos(h_total), P=X+ξE+ηN, where
|ξ|≤length/2 and |η|≤width/2. Interval-bound P over s,ξ,η boxes. Use the actual
production world_to_track projection and is_within_limits road interpretation
over the **entire** footprint, and require its projected lateral range to be
inside limit_bounds with 1m clearance as well. This is footprint containment,
not 3D body-height/collision clearance or uncertain yaw containment.

Projection is not certified by corner calls: centerline.closest_s, the hint
branch, eight iterative frame corrections and termination branches require
conservative range bounds. A test-only interval extension may enclose every
possible branch (including frame normalization); prove nonzero normalization
norms before division. Alternatively a rigorously enclosed local projection
may be used only after proving it contains every result of that production
projection for these boxes. Ambiguous section/projection branches, an unknown
closest_s range, insufficient leaf budget or unbounded normalization cause
`BODY_UNCERTIFIED`. Record the curvilinear result independently, but it cannot
override that rejection. If no sound world projection enclosure is available,
the finite run may legitimately report zero full geometry certificates.
Do not substitute an assumed straight road or interpret a bounding-box screen
as proof of the production world's body containment.

## Evidence, acceptance and bounded verification

Write one raw row for every start/configuration/phase/candidate, including
proven failures and uncertified cases. Record y,d,e,Y,H, coefficients, endpoint
residuals, certified extrema bounds, prefix/settling/probe status, worst interval
coordinates, denominator/heading/body bounds, both envelope bounds and all
overlapping reason flags. Preserve total candidate counts, per-category failure
counts, uncertified counts, no-candidate counts and per-configuration/phase
counts. State explicitly that start-grid survivors certify only those starts;
no interpolation of start windows or safe opportunity count is authorized.

For an informative sampled screen, use exactly the previous <=5m stations,
every crossed production knot, endpoints and certified polynomial extrema;
also use 1001 uniformly spaced u values for each continuation. Evaluate the
center and yaw-box screens, unfloored denominator, production heading/curvature
and both envelope interpretations at those points. Record all sampled failures.
`ALGEBRA_PASS` means only endpoint/nonreversal/extrema certification;
`SAMPLED_SCREEN_PASS` additionally means every sampled scalar/yaw-box gate
passed. Neither permits omission of interval gates or upgrading unsupported
body intervals. Implementation may explicitly reject unsupported world-body
certification for every candidate now; no future projection implementation is
required to complete this bounded diagnostic. In that case the exact blocker
is absence of a conservative enclosure for the production whole-footprint
world_to_track projection, and full candidates receive `BODY_UNCERTIFIED`.

Observation completion means exhaustive finite accounting and internally
consistent reproducible evidence, including a possible all-fail result.
`CERTIFIED_GEOMETRY_CANDIDATE` requires every algebra, prefix, composed scalar,
whole-body and endpoint-probe gate certified; partial/sampled survivors receive
separate names. Attach HEAD, dirty diff identity, design-document SHA256,
source/asset hashes, search constants, numerical algorithm/budgets and output
SHA256. Record this preregistration's hash before the run. Identity drift or
incomplete accounting invalidates the run. Repeat unchanged output generation
once for deterministic hash comparison. Never tune ranges, margins, speed,
phases, assets, arithmetic budgets or thresholds in response to results; a
changed design needs a new dated preregistration and retains old failures.

Before the asset run, bounded synthetic checks must cover: six endpoint
identities; known nonreversing quadratic and an interior-negative one; a
repeated extremum root; mirrored sides; degenerate roots; denominator <.5 that
the production floor would hide; bank-sign crossing with separate Planner
result; knot/seam/±1m-heading partitions; curved-road case where center/corners
pass but a body interval fails; an unsupported projection and budget exhaustion
that stay uncertified. Check exact arithmetic enclosures against production
point evaluations as consistency tests, never as proof from samples. Run
targeted release sim-driver tests, fmt, diff check and relevant clippy after
the test-only implementation; a broader suite is needed only if integration
boundaries change. Do not call ignored long gates accepted from ordinary tests.

This closes only a bounded geometry question. Traffic coverage/delays,
reachable uncertainty, reservation/revalidation, finite hold/return policy,
authority numbers and the B2 closed-loop contract remain subsequent gates.
No production B2 behavior, freeze, Stage C or long-duration acceptance follows
from this document or even a positive geometry observation.
