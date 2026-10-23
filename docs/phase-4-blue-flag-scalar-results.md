# TASK-4-8 B2 composed-scalar enclosure observation

2026-10-24. **COMPOSED-SCALAR ENCLOSURE ONLY / BODY_UNCERTIFIED / B2 NOT FROZEN.**
This is the run registered in
[the contract](phase-4-blue-flag-scalar-enclosure.md) (SHA256 `fcf94bb7…`),
over the 1,042,920 `R5B_PASS` candidates of the
[R5B observation](phase-4-blue-flag-r5b-results.md). Production behaviour is
unchanged, and the closed observations' results are retained.

The Opus D1 soundness audit (APPROVED WITH NOTES) ran before the asset run.
Two notes were fixed in `53ac54a`:

- TB1 widening is now 2×4 ulp around libm endpoint values. Under the ≤4 ulp
  assumption this is what is needed to enclose interior libm results.
- fma-residual exactness is not trusted below |x|<1e−280. Zero factors remain exact.

These items were approved as interpretations:

- tan is treated as TB1.
- Exact results are not widened.
- Sampled differences are flagged rather than aborting the run.

The measured platform error on the TB1 reference grid is ≤0.74 ulp. That is a
consistency check, not a proof.

## Results (candidates; overlapping categories not summed)

| Candidate scalar status | Count |
|---|---:|
| Evaluated (`R5B_PASS`) | 1,042,920 |
| Not evaluated (no algebra certificate) | 1,460,088 |
| `SCALAR_CERTIFIED` (all gates, all segments) | 403,023 |
| `SCALAR_PROVEN_FAIL` | 639,875 |
| `SCALAR_UNCERTIFIED` | 22 |

| Gate (overall over segments) | Certified | Proven fail | Uncertified |
|---|---:|---:|---:|
| Unfloored denominator n≥.5 | 1,042,920 | 0 | 0 |
| Heading addition ≤.15rad | 903,990 | 138,914 | 16 |
| Actual-bank envelope | 703,263 | 339,641 | 16 |
| Planner bank0/sign1 envelope | 703,061 | 339,844 | 15 |
| Center headroom w/2+1m | 592,919 | 449,978 | 23 |
| Yaw-box screen (reported, not certifying) | 587,096 | 451,191 | 4,633 |

Of the 156,438 searches, 86,638 contain at least one `SCALAR_CERTIFIED`
candidate. A search without one is not a proof that no forward settling
exists there. Per-configuration and per-phase tables are in
[summary.json](evidence/blue-flag-scalar/summary.json).

A `SCALAR_PROVEN_FAIL` means that, for some station in the recorded leaf, the
production computation yields a value violating the gate. This is subject to
TB1. The 22 uncertified candidates exhausted the registered 12-level / 4096-leaf
budget. The budget was not changed.

## Consistency with the closed sampled screen

- Every proven failure (639,875) also failed the closed sampled screen.
- Every gate reports 0 sampled failures inside a certified enclosure, and
  `cross-check-flags.csv` contains no rows.
- 400,381 certified candidates also passed the closed sampled screen.
- The other 2,642 certified candidates failed the closed screen. All of them
  are explained by the yaw-box screen: 2,567 FAIL and 75 UNCERT under the
  interval yaw-box. The old sampled screen included the yaw-box. The scalar
  certificate excludes it by contract, because the yaw-box is not a body
  certificate.

## Not established

Every candidate keeps `BODY_UNCERTIFIED` and `full_certificate=false`. Under D3
of the contract, the footprint containment (frame-map tube bound) and the
production-projection consistency contract are still required. A scalar
certificate is therefore **not** a safe opportunity. It is also not traffic,
reservation, hold/return, authority or B2 closed-loop acceptance, and results
are not interpolated between starts. TB1 remains a declared trust assumption.

## Reproduction and evidence

```
cargo test --release -p sim-driver --features observation blue_flag_scalar_observation -- --ignored --nocapture
```

The first run took 256s. It was repeated unchanged, taking 260s. A relative
`SCALAR_OUT` resolves against the crate directory, so the replay was moved to
`target/blue-flag-scalar-replay`. All six output SHA256 values match:
`PASS_UNCHANGED_REPLAY_SHA256`. The preflight's tracked diff is empty (HEAD `53ac54a`). Compact evidence is in
`docs/evidence/blue-flag-scalar/`:

- [preflight](evidence/blue-flag-scalar/preflight.json)
- [summary](evidence/blue-flag-scalar/summary.json)
- [output hashes](evidence/blue-flag-scalar/output-hashes.json)
- [replay](evidence/blue-flag-scalar/replay.json)

The large `scalar.csv` and `not-evaluated.csv` stay under `target/`.
