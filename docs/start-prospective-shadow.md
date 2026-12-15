# Prospective Formula grid shadow after route provenance checkpoint

Evaluate while still in the occupied Formula grid guide, at s230–280 before its authored drift. Use exact analytic endpoint jets, hold the existing roadway offset at the midpoint, and rejoin the same stock guide. Keep current steering, current-peer safety, and planner state unchanged. A shadow probe checks reserved swept-body and paint margins and compares ordinary V-safe with exactly the same observations. The reserve calculation is a rejection screen, not an authorization: active use would need the entire route including the common continuation consumable under one RouteId, and exact rejection/recertification of independently overridden steering.

| Native F5 seed | Early evaluations | >=0.35m shift | Positive paint+peer screening | Both geometry and screen |
|---|---:|---:|---:|---:|
| 42 | 283 | 120 | 0 | 0 |
| 57631 | 280 | 118 | 8 | 5 |
| 88579 | 286 | 107 | 14 | 6 |

Ten of the eleven nontrivial screen passes are free-running car #1; the other is #2 at seed 57631 tick 732, also unconstrained by the ordinary safety-speed cap on either route. Maximum shift of these 11 is 1.476 m. This does not demonstrate a convoy/unwinding benefit. The only observed >1 m/s finite safety-speed change was seed 88579 #21 tick 1044, s276.874: V-safe 21.114→29.597 m/s with the hypothetical geometry, but projected peers exceeded the reserved swept gap by 7.204 m, so avoid using it. Seed 42 #2 s248.046 has the smallest deficit among meaningful shifts (-0.101 m); do not trim the uncertainty to force it.

All three 45 s/20 Hz native state+pedal CSV hashes equal the unmodified 766c86da benchmarks (42/88579 from defer766base; 57631 from o766). Two unit fixtures passed: exact boundary jets and clear-vs-blocked relative motion. No actuation, full pair, desktop build or deployment. To run, enable RACING_EARLY_ROUTE_SHADOW=1 on the native Formula observer. Trace columns are tick, 1-based id, s, speed, stock V-safe, shadow V-safe, paint margin, peer margin, sampled max lateral divergence.
