# TASK-4-8 B2 certifiable offset representation contract

2026-10-23. **OPUS DESIGN CONTRACT / TEST-ONLY / B2 NOT FROZEN / NOT IMPLEMENTED.**
Answers the bounded question of the
[forward-settling judgment](phase-4-blue-flag-forward-settling-judgment.md):
an endpoint-preserving offset representation, and a floating-point evaluator
for it, whose endpoints, signed nonreversal and range can be certified
(including boundary contact) without a negative-slope tolerance.
It does not certify road geometry, the body projection, traffic or ownership
transfer. Production Driver/Planner/OffsetPath behaviour is unchanged.

## Diagnosis of the closed observation

The closed observation stored a power-basis quintic as binary64 coefficients.
Its terminal identities `q(1)=Y, q_u(1)=q_uu(1)=0` hold only for ideal
coefficients. After rounding they hold only approximately, so 1,738,760 stored
polynomials have an exactly negative terminal slope. A uniform evaluation
error bound then widens every endpoint that touches the range. Both failures
come from the representation. Neither can be repaired by a tighter epsilon.
Under this contract, terminal identities and the sign/range tests reduce to
exact comparisons of stored binary64 values.

## Representation R5B

Use the same continuation as before: `u=(s−S)/H∈[0,1]`, `b=Hd`, `c=H²e/2`,
`A=Y−y`. Write the quintic in Bernstein form with control points P0..P5 [m]:

```
ideal:  p0=y, p1=y+b/5, p2=y+2b/5+c/10, p3=p4=p5=Y
stored: P0=y, P3=P4=P5=Y            (bitwise copies, no arithmetic)
        P1=fl(y+fl(b/5)), P2=fl(fl(y+fl(2b/5))+fl(c/10))   (fixed op order)
```

Ideally this is the same quintic as the preregistered power form: Bernstein
terminal points p3=p4=p5 are exactly what (Y,0,0) means. **The stored control
points define the represented path.** Rounding P1/P2 changes only the initial
derivatives and never the terminal identities.

## Exact certificate (comparisons only)

Let σ=side. The certificate requires all of the following:

1. `σ(P1−P0)>0`, `σ(P2−P1)≥0`, `σ(P3−P2)≥0`. These are evaluated as binary64
   comparisons `P1>P0` etc. (mirrored for σ<0), so they are exact.
2. Finite positive H, and the existing SPAN/half-lap validity rules.
3. The initial C2 handover jump, computed exactly (rational, or error-free
   two-sum/two-product transforms):
   `J1=|5(P1−P0)−b|`, `J2=|20(P2−2P1+P0)−2c|` (u units), each ≤1e−10.
   This reuses the registered numerical-consistency threshold. It is a
   derivative-continuity bound only. It never applies to sign or range.

Condition 1 gives a monotone control polygon. By variation diminishing and the
convex hull, the stored polynomial then satisfies `σq_u≥0` on [0,1] and
`q∈[y,Y]`. Terminal `(Y,0,0)` holds exactly because P3=P4=P5. Contact with the
terminal boundary (P2=Y, or q touching Y) is therefore certified without any
error bound. In ideal terms condition 1 is `b>0, c≥−2b, 4b+c≤10A` (side-normalised).
It is sufficient for nonreversal but not necessary: the exact necessary
condition is the earlier quadratic `Q(u)≥0`. A failing polygon is
`R5B_POLYGON_REJECT` (conservative). It is **not** proof of reversal. The ideal
Sturm result may be recorded alongside it as a diagnostic. Degree elevation is
not part of this contract.

The initial value is exact (P0=y). The initial derivatives are not exact
identities in binary64, because b/5 and c/10 are generally unrepresentable.
This contract records J1/J2 exactly instead of claiming them.

## Floating-point evaluator contract

The evaluator is deterministic f64 with a fixed operation order and no FMA
contraction:

- `lerp(a,b,u) = clamp_between(a+u*(b−a), min(a,b), max(a,b))`.
- `u = (s−S)/H`. If `s≥S+H`, return exactly (Y,0,0). If `s≤S`, the caller
  uses the prefix path, so the settling evaluator is not queried there.
  Otherwise clamp u to [0,1] to absorb rounding of the division only.
- Value: de Casteljau over P0..P5 with `lerp`.
- Slope: `D_i=fl(P_{i+1}−P_i)` (i=0..4), de Casteljau with `lerp`, then
  `q_s=5·(result)/H`.
- Second derivative: `E_i=fl(D_{i+1}−D_i)` (i=0..3), de Casteljau with `lerp`,
  then `q_ss=20·(result)/H²`.

Properties proven by construction, not by error bounds:

- Every `lerp` output lies between its inputs, so evaluated values lie in
  [min P, max P]. Under the certificate that is [y,Y] exactly.
- A binary64 difference has the exact sign of the true difference (and is zero
  iff the operands are equal). So `σD_i≥0` exactly, D3=D4=0 exactly, and
  the evaluated `σq_s≥0` for every s. Multiplication and division by positive
  constants preserve sign, and 5·x cannot overflow for in-range offsets.
- E3=0 exactly. q_ss(1) is returned as 0 by the terminal branch.

Not claimed: monotonicity of the evaluated value sequence across adjacent s,
since rounding jitter is possible; bit agreement with the ideal polynomial;
or global world-path C2 (the reference stays C1).

## Interval interface for the geometry stage

`enclose(u0,u1) -> (q, q_u, q_uu)` intervals are computed by subdividing the
stored Bernstein form at u0 and u1 (de Casteljau), with outward-rounded interval
arithmetic: widen each operation by `f64::next_down`/`next_up`. The result is
the hull of the subdivided control-point intervals, then intersected with the
certified facts [y,Y], `σq_u≥0` and `q_u=q_uu=0` at u=1. That intersection is
sound because those facts are exact. This is the offset interface consumed by
the still-missing composed scalar/envelope and whole-footprint projection
enclosure. It does not supply that enclosure.

## Must preserve / non-goals

- Production Driver, RNG, physics, ranking, confirmed laps, wake and avoidance
  gates, and the production OffsetPath, are untouched. Code is
  `cfg(test, observation)` only.
- The closed observation and its failures stay as recorded. No completed
  constant, threshold, margin, budget, asset or seed is retuned.
- An asset run with R5B needs its own dated preregistration. The
  representation is the only changed variable; the population and the 16-pair
  grid are reused. That run is a separate step after this implementation.
- No scalar/body/traffic/reservation/hold/authority or B2 closed-loop claim.

## Verification plan (synthetic, before any asset run)

- (Y,0,0) is returned bitwise at s≥S+H and at the de Casteljau limit u→1.
  D3, D4 and E3 are exact zeros.
- Boundary contact: P2==Y and P1==P2 pass. A polygon that is one ulp
  non-monotone gives an exact `R5B_POLYGON_REJECT`.
- A case where the ideal quadratic Q≥0 but the polygon fails is reported as
  conservative reject, not as reversal.
- Mirrored σ=±1 give bitwise mirrored results for mirrored inputs.
- Dense deterministic u grids, including the 64 binary64 values just below 1
  and just above 0, and large |y| (offset near 10m). Every evaluated value lies in
  [y,Y] and every slope has σq_s≥0. These are consistency tests, not proofs.
- J1/J2 are computed exactly and agree with the Python Fraction tool on a
  fixed sample. A case with jump >1e−10 is rejected.
- Interval enclosure contains point evaluations on random-free fixed grids.
- Run targeted release sim-driver tests, fmt, clippy (warnings denied) and diff check.

Recommended implementer: Sonnet medium. No Opus audit required, because the
change is test-only, outside frozen production behaviour, and has no
cross-subsystem contract change. Run one bounded Opus audit only if the asset-run
preregistration changes the population or gates.
