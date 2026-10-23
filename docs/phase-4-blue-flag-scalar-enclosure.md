# TASK-4-8 B2 composed-scalar enclosure contract and preregistration

2026-10-23. **OPUS DESIGN CONTRACT + PREREGISTRATION / TEST-ONLY / B2 NOT FROZEN.**
Registered before any scalar-interval result on asset data. This follows the
[R5B algebra results](phase-4-blue-flag-r5b-results.md). It defines a sound
enclosure for the composed scalar gates of the
[forward-settling preregistration](phase-4-blue-flag-forward-settling.md),
which were `SCALAR_UNCERTIFIED` for every candidate. It also re-scopes the
whole-footprint body gate (D3). Production behaviour is unchanged. Earlier
results and failures are retained.

## D1 — what is enclosed

The certified object is the **value that the production code computes**. It is
not an idealised real-valued formula. Every gate quantity is enclosed by the
natural interval extension of the same production algorithm, using the same
operation order and the same branches, with outward rounding per operation.

- `+ − × ÷ sqrt` are IEEE correctly rounded and rounding is monotone. For
  x∈X, y∈Y the production result fl(x∘y) therefore lies in
  `[down(fl(lo)), up(fl(hi))]`, where lo/hi are the endpoint extrema of X∘Y.
  Widening by one ulp also encloses the exact value. Use the existing
  bit-level `up`/`down` (MSRV 1.85).
- **Trust base TB1:** `sin`, `cos`, `atan` and `powi` are not correctly rounded,
  and powi's order is unspecified. For these, assume a platform error of ≤4 ulp
  and widen each endpoint by 4 ulp. Evaluate them only on subintervals where
  the exact function is monotone: atan everywhere, sin/cos split at their
  extrema, powi by sign. TB1 is a declared assumption, not a proof. Check it by
  comparing against a 256-bit (or Fraction/series) reference on a fixed grid;
  that check is consistency, not proof.
- `min/max/abs/clamp/saturate/.max(c)` take their monotone interval
  extensions. When a comparison branch straddles an interval, evaluate the
  union of both branches. NaN-producing input is uncertified.
- Indexing and `floor`: split the station interval at every crossed knot so the
  index is constant on each piece. A knot point belongs to both closed pieces.
  The partition is the one registered earlier: trajectory/corridor stations,
  those stations ±1m for h, frame knots (0.5m), section knots and seams.
  Unwrap the station before splitting and wrap only at production queries.

## D2 — gate quantities and offset inputs

The definitions are unchanged from the forward-settling preregistration: T, K,
h, n=1−Kq (unfloored, n≥.5), `h_total=atan(tan(h)+q_s)`,
`|heading_add|≤.15rad`, `k_production=K/n+q_ss` (only after n≥.5 is proven),
`|k|v²≤.95·a_actual` and `≤.95·a_planner`, and center headroom with half
width + 1m. The yaw-box curvilinear screen stays a screen. It is reported, and
does not count as a body certificate.

- **Offset on the settling span:** the interval extension of the R5B evaluator
  algorithm itself (clamped-lerp de Casteljau with interval u, identical order).
  This encloses the evaluator's float outputs. It may then be intersected with
  R5B's exact facts (q∈[y,Y], σq_s≥0, (Y,0,0) at s≥S+H), because those are
  proven for those outputs. R5B `enclose()` encloses the exact polynomial
  rather than the evaluator, so it is not used for gates.
- **Prefix [start,S]:** the interval extension of production
  `OffsetPath::{dt,dt1,dt2}`, including `saturate` and the u-endpoint branches.
- **Probe [S+H,S+H+5m]:** q=Y, q_s=q_ss=0 exactly.
- **a_planner** = `max_lat_accel(v,0,1,1)` is a point value for fixed v. Compute it
  once, exactly as production does.
- **a_actual** = interval extension of `max_lat_accel(v, bank, 1, sign)`,
  including `axle_state`, `wheel_mu` and all four fixed iterations. bank comes
  from the interval extension of the frame-table lerp `frame_at(s).banking`.
  When the k interval contains 0, take the minimum over sign ∈ {−1,0,+1}.
  No monotonicity in bank is assumed.

Leaf budget, unchanged from the earlier registration: depth-first, left before
right, midpoint bisection, at most 12 levels per initial piece and 4096 leaf
visits per candidate per gate. A gate is checked inclusively on enclosures:

- `SCALAR_CERTIFIED`: every leaf's enclosure satisfies the gate.
- `SCALAR_PROVEN_FAIL`: some leaf's enclosure lies entirely on the failing
  side. The production computes a violating value for some station in that
  leaf. Its coordinates are recorded.
- `SCALAR_UNCERTIFIED`: neither of the above within budget. No epsilon applies.

Report each gate and segment (prefix/settling/probe) separately. A candidate is
`SCALAR_CERTIFIED` only if every gate and segment is.

## D3 — re-scoping the whole-footprint body gate (design decision)

The earlier preregistration required a conservative enclosure of production
`world_to_track` over the entire rigid footprint. That projection uses
closest_s, a hint branch, up to eight frame corrections, and termination by
iteration cap. No production path ever projects body footprint points. The
projection's consumers are the vehicle reference coordinate (`world.rs`) and
the wheel ground-contact queries (`ground.rs`). The earlier requirement
therefore bound the certificate to the behaviour of a solver on inputs it is
never given. That is why the certificate was unreachable, and it does not
correspond to a physical safety property.

Decision: the body gate is split into two parts, both in a later contract.

- **Footprint containment:** prove that every point of the rigid footprint lies
  in the frame-table road region shrunk by the 1m clearance. Use a tube
  (local-inverse) bound on the frame map `Φ(σ,τ)=position(σ)+lateral(σ)τ`,
  with no reference to the production solver.
- **Production-projection consistency:** prove only at the points that
  production projects (the vehicle reference and the four wheel contacts) that
  the production result lies in the enclosure from the first part. Otherwise
  that part stays a runtime-monitored property in Stage C.

Until that contract is satisfied, every candidate keeps `BODY_UNCERTIFIED` and
`full_certificate=false`. This decision applies to new observations only. The
closed results are not reinterpreted.

## Preregistered observation

- **Population:** the 1,042,920 `R5B_PASS` candidates, identity-checked against
  `target/blue-flag-r5b/candidates-r5b.csv` and its manifest SHA256. Candidates
  without an algebra certificate cannot be fully certified, so they are listed
  and not evaluated. Same assets, configurations, phases and grid. No tuning.
- **Per candidate and gate:** status, the worst bound with its station
  interval, leaves used and failure category. Each envelope is reported
  separately.
- **Counts:** `SCALAR_CERTIFIED`, `SCALAR_PROVEN_FAIL` and `SCALAR_UNCERTIFIED`
  per gate, segment, configuration and phase, plus searches with ≥1 scalar
  certificate. Overlaps are not summed. Cross-tabulate against the closed
  sampled-screen flags; a sampled failure inside a certified enclosure is an
  implementation error.
- **Determinism:** parallelism via `std::thread::scope` only, no new
  dependencies, outputs in a fixed order. Run one unchanged replay with SHA256
  comparison. The preflight records HEAD, dirty diff, this document's SHA256,
  sources and inputs.
- **Evidence:** `target/blue-flag-scalar/`, plus compact evidence and a results
  document under docs. If runtime exceeds 6 hours, stop and report. Do not
  shrink the population or the budget.

## Verification before the asset run

These synthetic checks are consistency tests, not proofs:

- The enclosure contains production point evaluations on dense grids for T, K,
  h, bank, limit_bounds, OffsetPath, the R5B evaluator, both envelopes and
  every gate. This includes knot-straddling intervals, the seam and the ±1m
  heading shift.
- TB1 reference grid check.
- Union of straddled branches, using the dt1 endpoint and the clamp.
- A sign-straddling k selects the minimum over three signs.
- A constructed `SCALAR_PROVEN_FAIL` (n<.5 hidden by the production floor) and a
  budget-exhausted `SCALAR_UNCERTIFIED`.
- Tooling: targeted release tests, fmt, clippy with warnings denied, diff check.

Recommended implementer: Sonnet high, because interval extension of the
envelope iterations is delicate. Run one bounded Opus audit of D1 soundness
(the trust base, branch unions and partition) before the asset run counts are
accepted.
