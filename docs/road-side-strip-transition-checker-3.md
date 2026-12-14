# Matched seed 3 rejects the transition-strip port

Five-family research build; same Aoyama dry ROAD source,
24 cars/five laps/no pits, venue walls, exact fixed seed 3, same executable
with diagnostic opt-in off vs on, one BelowNormal process at a time.

| Metric | Stock experiment base | Transition strip |
| --- | ---: | ---: |
| First checker tick / leader | 36745 / #1 | 36745 / #1 |
| All accepted results tick | 38937 | 39218 |
| Finish / DNF / stops / nonfinite | 24 / 0 / 0 / 0 | 24 / 0 / 0 / 0 |
| Passes | 2 | 3 |
| Contact ticks / strong ticks | 235 / 20 | 314 / 27 |
| Peak simulated contact load | 8.51g | 8.51g |
| Train ticks | 179 (2.98s) | 558 (9.30s) |
| Clear-slow maximum | 32 ticks (.53s) | 298 ticks (4.97s) |
| Clear-slow total vehicle-ticks | 32 | 1051 |
| Peak center distance beyond white | 2.568m | 2.528m |

Use the exact definitions in road-side-strip-transition-checker-42.md;
these are longitudinal profile/spacing diagnostics, not episode counts.
Neither published the experimental branch nor ported to the nine-car solver.
The queued 1812594824 case was stopped and produced no measured result.

## Source of the observed long coast

- #16 at tick16496–16771, from s3716.63m, t+5.75m. Profile 132.71→153.80km/h
  across sampled points; held speed ~53.4km/h. Only strip use was
  tick4717–4727 at s1684.65m, >11,700 ticks before the coast.
- #11 at tick23465–23762, from s3722.07m, t+5.54m; profile 135.93→156.03km/h.
  Held at ~53.4km/h. No preceding strip episode was logged for #11.
- Both recorded FreeAir, safe cap infinite; binding target EngagementAbort,
  reason release_yield, lateral return path_in_motion. Original decision
  opponents were internal IDs 13 and 9, respectively (one-based 14 and 10).
  The audit corridor has no car in the next 30m within ±2m during this
  exposure. Brake was zero for most samples. These are downstream race
  interactions, not an active strip cap. The held strip changed traffic
  evolution enough to expose the issue; causality beyond that is not implied.

## CPU cost, separate from full solver wall variation

- Directly timed eligibility/forecast: 17,747 calls, 167.239ms total,
  9.42µs/call and 4.264µs per native step. That is 0.103% of the candidate
  4.127ms/tick total, or 0.43% of its ~0.992ms/tick native contact, aero wake,
  vehicle and projection slots combined. Stock has no calls.
- Stock had 4.302ms/tick total (driver 3.248ms, those physics slots ~1.016ms);
  candidate 4.127ms/tick (driver 3.100ms, those slots ~0.992ms).
  The faster observed wall time is not attributed to screening: dynamics
  differ and host timing is not a deterministic simulation result.
