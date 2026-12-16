# GT3 grid convergence and held-return causal audit

Native Aoyama 24-car fixed seeds. No active policy edits.

The race-state replay establishes two different mechanisms:
1. The start handover has only one axis. Dry seeds 40493 / 547197
   and wet seed 57631 all set the first merge target to the solo
   reference (24/24 each, actual destination mt, not initial offset).
2. An alternative route can be physically usable yet expose a later
   slowdown which is controlled by a different engagement policy.

For dry 40493, the paired #9 opening states are identical at +15.3 s
(334.135 m, 154.777 km/h). The stock authored hold moves toward the
solo line even before its zero-target merge begins at s=407.108.
P52's monotone splice took a certified +3.326 m shoulder instead.
At +16 s stock follows #6 and sees a 129.463 cap, brake 66.37%.
The trial follows the open route with a 212.629 cap and 0.13% brake,
reaching 602 m rather than 578 m at +21 s. These are real trajectory
and pedal changes, not extra time in an attack mode.

At +90.4 s P52 #16 (59.80 km/h; no finite forward safety limit) adopts
a raw 56.74 km/h release bound from #14, 9.47 m BEHIND, because the
return is blocked. #14 itself follows #16. The original pass opponent
was #17, not the return speed reference. Dry 40493 slow triples at
+45..135 grew from 3.2 s to 14.2 s and P52 was rejected. See the prior
native artifact checksums at 02982d4f.

Production dry 40493 stock also exhibits reciprocal cap: +104.8 s
#10 s=3839.739, v=73.023, selected peer #17 ds=-7.781 and bumper
gap 3.187 m. Raw cap 60.977. All four observed rear peers passed
the existing short held-path separation test; no nearby peers ahead.
The stock gate did not identify a slow feedback regime. The P52
instance is already congested but sits above the exact 54 floor,
so that separate floor gate rejects evidence.

The read-only id trace was byte-identical through 36,000 stock samples.
The geometry logger in this branch independently separates current
route ownership, braking-horizon and full look-ahead paint and legal
margins (with yawed body and actual tracking error) from mere permission
to return. This is a diagnosis, not grounds to weaken paint, brakes,
side clearance or approved return envelopes.
