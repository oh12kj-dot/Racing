# Car performance variation (Phase 5 prerequisite)

2026-10-26. **OPUS DESIGN CONTRACT: APPROVED.** This is ADR-0010. The user
approved the direction on 2026-10-26: real races have car-to-car differences
in top speed and acceleration, and the simulator has none.

## Problem

All 24 cars use one spec (`gt_proto_a`) and share one `RacingLine`/`SpeedProfile`
(`racing_line.rs`: "車種別プロファイルは Phase 3 以降の課題"). Abilities may not
change `v_max` (ARCHITECTURE §6). With identical power and drag, a straight-line
pass is physically unavailable (P5-2a/2b, `phase-5-engagement.md`). Real fields
differ by manufacturer concept (engine, aero trim, mass) even under BoP.

## Must preserve

- `crates/sim-vehicle/**` is untouched. Variants are **spec data only** (`assets/vehicles/*.spec.json`).
- CLAUDE.md §5 invariants. Abilities still never change `v_max`; differences
  come from physics parameters.
- Determinism. With an all-`gt_proto_a` field, every existing test and digest
  is **bitwise unchanged**. The variants are opt-in per car.

## Variants (fixed now; engineering estimates of GT3/BoP-scale spread)

There are four specs. Each is derived from `gt_proto_a` and differs only in
the listed fields. Dimensions, tyres, brakes, suspension and gearing are
identical. The values are design choices representing a BoP-scale spread, a
few km/h of top speed. They were **not** chosen from overtaking results.

| Spec | Concept | Torque curve × | `cd` × | `cl_front`/`cl_rear` × | Mass |
|---|---|---|---|---|---|
| `gt_proto_a` | baseline | 1.00 | 1.00 | 1.00 | 1245 kg |
| `gt_proto_b` | low-drag, power | 1.03 | 0.95 | 0.94 | 1250 kg |
| `gt_proto_c` | high-downforce | 0.99 | 1.05 | 1.07 | 1240 kg |
| `gt_proto_d` | light, balanced | 0.98 | 1.00 | 1.02 | 1225 kg |

`assets/vehicles/README.md` lists each spec with its concept. The visual
generator may reuse `gt_proto_a` geometry.

## Per-spec racing line

`World` keeps a cache of `RacingLine`s keyed by spec identity. Each car's
Driver uses the line and `SpeedProfile` generated for **its own** spec, in
the same generation order. `World::attach_racing_line` keeps working for
single-spec worlds and behaves bitwise as before. Corridor and trajectory
depend only on width, which is identical for all specs, so only the speed
profile differs.

## Field assignment

Field assignment for multi-spec runs is a deterministic, recorded mapping
`car_index → spec`. The default 24-car mixed field uses `index mod 4` in the
order A, B, C, D. It is used only by tests or apps that ask for it.

## Verification

1. **Spec loading:** every spec loads and validates.
2. **Baseline unchanged:** all-`gt_proto_a` worlds keep every existing digest and
   golden unchanged. The full workspace passes.
3. **Free-air table:** for each spec and for driver abilities as in the P5 fixtures
   (pace 0 and pace 1), record lap time, top speed at the end of the longest
   straight, and minimum speed at the hairpin. Report only.
4. **Mixed race:** a 24-car race for 60 minutes, seed `0x4900_0001`, with the
   mixed field. Report overtakes, contacts by kind, rear-end, TASK-4-9 criteria
   1–3 (centre gap), Pressure and commit counts, and gap distributions.
   - Thresholds are criteria 1 and 2 (integrity, no rear-end) only.
   - Overtakes are reported without a threshold.
5. **S-03 validation, fixture P5-2c (preregistered).** P5-2b's predicates, with
   the attacker on `gt_proto_b` (pace 1) and the lead on `gt_proto_c` (pace 0).
   This checks that the P5-2 chain (Commit → Alongside → Resolve) completes
   when the physics gives a straight-line delta.

## Out of scope

- Slipstream strength recalibration. It would be a separate task, and it
  requires reference sources preregistered before any change.
- Braking-zone passes (A) are the next Engagement slice.
