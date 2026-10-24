# TASK-4-8 B2 footprint containment observation

2026-10-24. **GEOMETRY CANDIDATES (D3) / NOT A SAFE OPPORTUNITY / B2 NOT FROZEN.**
This is the run registered in
[the footprint contract](phase-4-blue-flag-footprint-containment.md)
(SHA256 `4b328bb1…`). It covers the 403,023 `SCALAR_CERTIFIED` candidates of
the [scalar results](phase-4-blue-flag-scalar-results.md). Production behaviour
is unchanged.

The Opus F2 audit gave APPROVED WITH NOTES, with the fix in `82e1d1f` applied
before the run. The step-1 reach bound is now `hl|E|+hw|N|`, so it no longer
assumes that E and N are exactly orthonormal. The audit approved the rest:

- continuity at frame knots (the exact lerp map; the seam frame is bit-identical)
- the affine lower bound on ∂g/∂σ
- the slice-line superset
- the skip rule
- the window-end existence signs

## Results

| Footprint outcome (candidates) | Count |
|---|---:|
| Evaluated (`SCALAR_CERTIFIED`) | 403,023 |
| `BODY_CERTIFIED` = `CERTIFIED_GEOMETRY_CANDIDATE_D3` | 400,440 |
| `BODY_UNCERTIFIED` | 2,583 |
| `BODY_FAIL_INDICATED` | 0 |

Uncertified reasons overlap, so they are not summed:

| Reason | Candidates |
|---|---:|
| Station budget exhausted | 2,499 |
| Lateral bound unresolved | 2,506 |
| Non-monotone | 0 |
| Existence not proven | 0 |
| Denominator | 0 |
| Unsupported | 0 |

All uncertified candidates fail in the probe segment. Prefix and settling
account for 38 and 291 of them. Of the 86,638 searches with a scalar
certificate, 86,152 contain at least one D3 geometry candidate. Uncertified
counts are 862, 802 and 919 at phases .25, .5 and .75. Every configuration
retains certified candidates (8,751–35,626 per configuration). The full tables
are in [summary.json](evidence/blue-flag-body/summary.json).

The interval curvilinear yaw-box screen agrees with this result on 400,189
certified and 2,354 non-certified candidates. It disagrees in both directions:
213 BODY_CERTIFIED candidates have a yaw-box FAIL, and 180 BODY_UNCERTIFIED
candidates have a yaw-box CERT. The box is neither necessary nor sufficient
for footprint containment, as the contract expects.

## Meaning and limits

`CERTIFIED_GEOMETRY_CANDIDATE_D3` combines three certificates:

- R5B offset algebra
- the composed scalar gates
- planar whole-footprint containment in the frame-table road with 1m clearance

The containment is stated for the ideal preimage, subject to TB1. Production
`world_to_track` consistency is not claimed here: F3 assigns it to a per-tick
runtime monitor in the B2 closed-loop contract. These certificates are for
fixed speed, grip 1 and no traffic. They hold only at the registered start
stations, and start windows are not interpolated. 3D body height and
car-to-car clearance are not covered. They are not safe opportunities. Still
open are fully delayed traffic coverage, reachable uncertainty,
reservation/revalidation, finite hold/return, authority numbers, the
closed-loop B2 contract and Stage C.

## Reproduction and evidence

```
BODY_OUT=<absolute path> cargo test --release -p sim-driver --features observation blue_flag_body_observation -- --ignored --nocapture
```

The first run took 1,814s and the unchanged replay took 1,920s. The SHA256 of
`body.csv`, `not-evaluated.csv`, `summary.json` and `output-hashes.json` match
between the two. `preflight.json` differs only in its recorded output directory
field. Compact evidence is in `docs/evidence/blue-flag-body/`:

- [preflight](evidence/blue-flag-body/preflight.json)
- [summary](evidence/blue-flag-body/summary.json)
- [output hashes](evidence/blue-flag-body/output-hashes.json)
- [replay](evidence/blue-flag-body/replay.json)

`body.csv` stays under `target/blue-flag-body`.
