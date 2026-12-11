
# Aoyama Ring: main straight and pit corridor

- Shared venue wall source: main-straight right outer barrier, pit outer barrier, and a two-sided pit/racing separator (3760 m to S/F to 170 m). Both entry and merge are open. Authored null end means the exact lap length and joins the strip at 0 m with identical vertices.
- The paved pit lane, bay and stall marks are exported from aoyama_ring.pit.json; both main-road white lines, existing racing/pit rules and physical pit pavement remain unchanged. The pit overlay avoids repainting the main road.
- Verification: cargo test --release -p sim-track --test venue; cargo test --release -p sim-core --test venue_pit --test venue_wall_runtime --test venue_wheel_surfaces --test venue_fast_runoff. The new paired run leaves existing venue surfaces in both variants and compares the full pit-stop trace against the prior venue (without the new straight/pit barriers).
- First follow-up: extend venue detail to the remaining corners and straights, then tune the scenery and camera angles at the opens and finish line.

- Shipping release installed via the existing Race Spectator shortcut. All 21 targeted tests passed. The staged race used 24 cars and reached the chequered flag; the live package booted from the shortcut's launcher. Existing car packages and launcher hashes were preserved. Rollback files and screenshots: build/venue-pit-release-20261210/.
