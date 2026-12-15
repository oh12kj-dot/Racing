# Same-time shadow: an ordinary-looking veto can protect a real contingency

Evaluate exact production path at the ego's time-consistent travelled station, and exact production peer lateral function using the peer’s matching station and time. No traffic state, override, predictor or actual braking is changed. This read-only 100 Hz constructive sample includes nominal constant speed, the observed lead-model deceleration with normal ego response, and plausible lead braking with varied onset and effort. The physical boxes are conservative projected extents and ordinary lateral margin, not exact rotating SAT. A negative separation is a reachable conflict in this model; a positive sample over a set of brake cases is not a proof of safety, and not the basis for permissive actuation.

| F5/57631 egocar #3, peer #2 | Outcome at decision tick824 / s321.7697 |
|---|---|
| Existing decision | Projected overlap true, current overlap false, independent brake-on-route false. |
| Same-time nominal | Minimum screening margin +1.4493m over 2s. |
| Observed lead deceleration (0) and ego response | Minimum margin +1.9677m. |
| Immediate lead brake screen | Lead brake 12.0m/s², ego responds at 0.50s with 19.9944m/s², projected overlap enters at 1.67s; min margin −0.3240m. |

The 12m/s² braking contingency is not exotic in this trace; the existing lead model registered 17.8887m/s² on that peer at tick800. No hindsight was supplied as driving input. The exact witness refutes removing stock braking merely because the constant-speed forecast falls out of temporal sync: the unchanged path still leads into the adjacent braking peer’s feasible occupancy. Across 51 local decisions, 50 are stock projected-only, 19 have nominal overlap, 6 observed-response overlap and 26 contingency overlap; union 26. None of the other 24 sample misses authorizes relaxing ordinary guard. A next candidate should alter when the ego route crosses the field against those plausible contingencies, not remove this safety logic.

Native 45s/20Hz Formula replay baseline and same binary shadow OFF/ON were all byte-exact (CSV SHA-256 FD432ABB935B1E0765E744A5146014C0C2492B4A615D9C173202C0411CD65C15). Trace flag RACING_PEER_ROUTE_TRACE and TIMESWEEP diagnostics. No actuation candidate, full qualifying pair, publish or deploy.
