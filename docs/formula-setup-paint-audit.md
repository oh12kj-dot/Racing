# Formula setup paint audit and rejected veto (766c86da)

Desktop Aoyama assets, AX-26 F8/57631, paired with unchanged 766c86da.
Read-only stdout/stderr shadow shared all 44,160 20 Hz rows through 92 s
with independently instrumented baseline.

| Car | Exact commit (sim tick, perceived station) | Setup and horizon | Minimum true body margin |
|---|---|---|---|
| #10 | 3610, 2907.43 m | q0→+3 m over 206.81 m, 535 m through exit | −1.776 m at s3324.65, first fails s3306.68 |
| #23 | 4185, 2926.59 m | q0→+3 m over 189.31 m, 515 m through exit | −1.778 m at s3323.82, first fails s3307.85 |

Both commits came from try_setup, which returns before the ordinary
try_attack side-choice loop. Its existing procedure certifies the
clamped geometry, not whether the raw requested chassis actually
fits the painted road through the corner. The independent observer used
reference lateral coordinate plus the authored offset, projected yawed
chassis, front/centre/rear stations, and native TrackFrame paint widths.
The road itself does not require putting either chassis outside paint.
Holding the same relative q as reference turns can lead out of the
paint even on essentially zero centreline curvature after the corner.

## Counterfactuals (not release code)

- Vetoing infeasible existing path choices at their true paint
  envelope, without changing braking or underlying traffic gates,
  physically first diverged at +37.55 (#23, earlier s1238.94 setup).
  Both witnessed 54 km/h episodes vanished and #10/#23 centre-out
  time in s3200–3790 fell 4.50/2.45 vehicle-s to zero. Nevertheless
  +120s severe count rose 2→6, peak 66.33→221.08 kN and true sub-60
  high-profile exposure 3.4→5.9 vehicle-s. The worst new impact is an
  aligned pack approach: at +66.450 #17 was 82.95 km/h behind #15 at
  47.60, centre gap5.485 m and lateral gap0.58 m; #14 was the selected
  farther safety lead; +66.467 #17 hits #15. Reject.
- A diagnostic-only station window s2890–2940 kept earlier dynamics
  untouched; its first physical change was +57.85 (#11, s2925.29).
  #10's false cap 1.70→0.75s, #23's 1.75→1.55s. #23 centre-out
  2.45→2.85s. By +120s hard count 2→4, peak66.33→125.42 kN
  (#23/#24 +116.633), passes1→0, high-profile sub60 3.4→2.2 vehicle-s.
  Reject this too; the station window is not a product design.

Next credible design is a known-legal continuous attack+escape pair
with room and realistic braking predictions, disallowing a carry-over
of the unusable relative q past its feasible physical corridor rather
than a late clamp. Nothing here establishes that a static paint veto
makes the new trajectories safe end to end. No emergency, class,
driver ranking, or deployment changes.