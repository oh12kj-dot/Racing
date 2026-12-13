# Aoyama Ring pit throat verification

Shipped baseline: RaceSpectator-board-20261212 (-SimAppVenueWalls). Same rendering frame asset and physics DLL as the previous wheel-fix stage. Baked wall faces measured at 0.5 m longitudinal intervals around the approximately 2.2 m-wide car path: minimum clearages are 3.83 m at the start of the pit divider, 4.15 m in the speed-limited lane and 4.30 m on exit. The full 7 m-wide pavement strip clears the entry wall by at least 1.43 m. Including the main road, sampled emitted pavement triangle coverage is complete at 0.25 m longitudinal spacing for the center and both sides of the car envelope through entry, start/finish seam and exit. The pit garage pad fronts are behind the outer perimeter and begin beyond the mouth, rather than representing a route through the garage shutters.

Rendering fix: dashed branch marking only where pit envelope intersects the main edge, pavement-only directional arrows and PIT IN stencil. Leave walls, collision, vehicle and steering unchanged. App QA can disable the cues with -SimAppNoPitMarkings for a same-camera visual A/B. QA camera names: pitentry-driver and pitentry-overview.

Physics regression:
cargo test --release -p sim-core --test phase6b_procedure desktop_pit_entry_wall_regression -- --nocapture
Explicitly load the authored Aoyama wall collision for this fixture only. Solo stops at box 0, 12 and 23 all serviced and released, rejoined to cross the start/finish line, and logged 0 outside legal wheel-limit samples and 0 recoveries. No simulated wall surfaces or car physics were changed to produce this result.
