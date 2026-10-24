# TASK-4-8 B2 footprint containment contract and preregistration

2026-10-24. **OPUS DESIGN CONTRACT + PREREGISTRATION / TEST-ONLY / B2 NOT FROZEN.**
Registered before any footprint result. This implements decision D3 of the
[scalar contract](phase-4-blue-flag-scalar-enclosure.md). It runs over the
403,023 `SCALAR_CERTIFIED` candidates of the
[scalar results](phase-4-blue-flag-scalar-results.md). Production behaviour is
unchanged.

## F1 — what is proven

For a vehicle pose at station s, let F(s), B(s) and C(s) be the production frame
tangent, lateral and position. The pose is

```
X = C(s) + B(s)(T+q)
E = F cos h_total + B sin h_total,   N = −F sin h_total + B cos h_total
P(ξ,η) = X + ξE + ηN,   |ξ| ≤ length/2, |η| ≤ width/2
```

The road frame map is `Φ(σ,τ) = Pf(σ) + τ·Bf(σ)`, built from the production
`frame_at`: position lerp, normalised tangent lerp `Tf`, and Gram–Schmidt lateral
`Bf`. The **ideal preimage** of a world point P is the σ* that solves
`g(σ;P) = (Pf(σ) − P)·Tf(σ) = 0` inside a registered window. Its lateral
coordinate is `τ* = (P − Pf(σ*))·Bf(σ*)`. This is the equation that production
`world_to_track` iterates on. Here it is solved by proof, not by that solver.

`BODY_CERTIFIED` means that every footprint point, at every station of the
prefix, settling and probe segments, has a unique ideal preimage in the window
and satisfies `r(σ*)+1m ≤ τ* ≤ l(σ*)−1m`. The bounds come from corridor
`limit_bounds`. This is planar footprint containment in the frame-table road.
It is not 3D body or height clearance, and it is not collision clearance with
other cars.

## F2 — method (slice formulation)

The registered window is `W = [s.lo − 8m, s.hi + 8m]`. For each station leaf
S∋s, split W at the frame knots (0.5m) and seams. On every σ-piece Σ, use the
interval extension of production `frame_at` (D1 rules from the scalar contract,
with TB1 for sin/cos).

1. **Uniqueness (monotone foliation).** Prove `∂g/∂σ > 0` on every piece of W
   for all footprint points. Use the one-sided derivative inside a frame piece:
   `Pf'·Tf + (Pf − P)·Tf'`, where `Tf'` is the derivative of normalize(lerp).
   The bound `|Pf − P| ≤ |Pf − X| + ρ` is sufficient, with ρ = half the
   footprint diagonal. g is continuous at knots, so positive one-sided
   derivatives on every piece make it strictly increasing on W.
2. **Existence in W.** Prove `g(W.lo;P) < 0 < g(W.hi;P)` for the whole
   footprint. At fixed σ, g is affine in (ξ,η), so its range over the rectangle
   is computed exactly with corner terms. Together with step 1, every footprint
   point has exactly one σ* in W.
3. **Slices.** At fixed σ, g=0 is linear in (ξ,η), and `E·Tf ≥ cos(.3)`-class
   denominators are needed. If an `E·Tf` interval contains zero, the leaf is
   uncertified. Solve `ξ(η)` and substitute it into τ, which gives the affine form
   `τ = a(σ) + b(σ)η`. Bound τ over η∈[−W/2, W/2]. This bounds the slice line
   through the rectangle, a superset of the true slice segment, so the bound is
   sound and conservative. Skip a piece only when the ξ(η) enclosure misses
   [−L/2, L/2] for every η, because then no footprint point has its preimage
   there.
4. **Check.** On every piece, `τ.lo ≥ max r(Σ)+1` and `τ.hi ≤ min l(Σ)−1`.
   The thresholds are inclusive, with no epsilon.

**Budget, new for this gate and fixed before results:** at most 4096 station
leaves per candidate (shared by the prefix, settling and probe), at most 12 σ
bisection levels per piece, and depth-first, left-first midpoint bisection on
station leaves. Initial station pieces are the scalar run's registered partition.

**Outcomes:**

- `BODY_CERTIFIED`: every leaf passes steps 1–4.
- `BODY_UNCERTIFIED`: anything else.
- `BODY_FAIL_INDICATED` (diagnostic only): with steps 1–2 proven, some slice τ
  enclosure lies entirely outside its bounds. The slice line includes virtual
  points beyond the bumper, so this is not a proof that a footprint point
  leaves the road. Record the station and σ.

Also record the out-of-plane enclosure `(P − Pf(σ*))·Nf(σ*)` as a diagnostic.

## F3 — production-projection consistency (D3 part 2), decided

The production projection acts on the vehicle reference point and the wheel
contacts of the **actual** vehicle state. In closed loop that state deviates
from the planned pose, so proving the projection on planned poses would not
constrain the real system. This part is therefore assigned to the B2
closed-loop contract as a per-tick runtime monitor. The monitor checks three
things:

- `world_to_track` terminated by `|g| ≤ 1e−9`, not by the iteration cap.
- Its s lies in the window around the hint.
- Every wheel contact's surface is within limits.

It is **not** claimed by this observation.

With that assignment, a candidate with R5B_PASS, SCALAR_CERTIFIED and
BODY_CERTIFIED receives `CERTIFIED_GEOMETRY_CANDIDATE_D3`. The suffix marks the
re-scoped body definition. This is still not a safe opportunity: traffic,
reachable uncertainty, reservation, hold/return, authority numbers and the
closed-loop contract remain open. No interpolation between starts is allowed.

## Preregistered observation

- **Population:** the 403,023 `SCALAR_CERTIFIED` candidates, checked against
  `target/blue-flag-scalar/scalar.csv` and its SHA256 in
  [output-hashes.json](evidence/blue-flag-scalar/output-hashes.json). The other
  candidates are listed and not evaluated. Inputs are unchanged: assets,
  vehicle `params.dimensions` and the 1m clearance.
- **Reported:** BODY outcome counts per configuration, phase and segment;
  `CERTIFIED_GEOMETRY_CANDIDATE_D3` counts; searches with ≥1 such candidate;
  failure reasons (non-monotone, existence not proven, denominator, lateral
  bound, budget); and FAIL_INDICATED diagnostics. Cross-tabulate against the
  closed curvilinear yaw-box screen. The box is not a body certificate in
  either direction.
- **Determinism:** the same rules as the scalar run. Use an absolute
  `BODY_OUT` path, run one unchanged replay, and compare all SHA256 values.
  The preflight records HEAD, a clean diff, this document's SHA256, sources and
  inputs. If the run takes longer than 6 hours, stop and report. No tuning.

## Verification before the asset run

These synthetic checks are consistency, not proof:

- A straight flat road: the certified τ range contains the exact rectangle
  extent, including the analytic corners.
- A constant-radius arc: the exact preimage of the corners is known in closed
  form and lies inside the enclosure.
- A curved road where every sampled corner passes but an interior edge point
  violates. The body must not be certified.
- A banked/elevated frame: the enclosure contains production `world_to_track`
  results for dense footprint points, wherever production converged.
- The window-end existence fails when the window is too short. A ±W/2 slice
  near a parallel edge makes the denominator uncertified.
- A non-monotone g, for example a footprint beyond the centre of curvature,
  stays uncertified.
- Seam crossing and budget exhaustion.
- Tooling: targeted release tests, fmt, clippy with warnings denied, diff check.

Recommended implementer: Sonnet high. Run one bounded Opus soundness audit of
F2 steps 1–3 before the asset run.
