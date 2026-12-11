
# Endurance acceptance and replay tail

## Baseline desktop build
- Launched the original Race Spectator shortcut target with its venue flag, APP configuration, 24 cars, five laps and seed 1812594824. The final classification displayed FIN / 5 for all 24 cars. Winner #4 at about 439.8 s and the last car at about 465.3 s.
- Independently sampled the exact installed Rust DLL at 10 Hz against exported outer wall geometry, before any presentation change. No non-finite car positions or reported wall escapes; minimum sampled centre-to-wall lateral clearance 1.32 m during off-line samples. This is a sampled centreline-relative check, not a claim of exhaustive collision proof.
- Checked rendered shots at start and during all five laps for subjects visible in the sampled cuts. Fast-forward at 4x reached the live edge while two simulations ran in parallel. Separately at 1x and 1920x1080, the three ten-second intervals between checkpoints took 9.944, 10.022 and 10.037 wall seconds. This assesses sustained playback progress, not individual rendered frame times.

## Fix
The viewer previously continued simulating after all cars had crossed the line, up to its recording capacity. The app now ends computation four seconds after the whole field is either classified or no longer running, while retaining the complete replay. Lapped cars get their next line crossing after the winner just like the existing HUD. Scripted benchmarks keep their existing behavior unless they opt into the end-of-field rule. No Rust simulation or track/vehicle asset changes.

## Fix verification and desktop release
- The packaged finish self-test wrote pass; it covers a lapped car finishing at its next crossing, an already-retired car, and the exact four-second buffer.
- Controlled Shipping replay with 24 cars and one lap retained all 24 results (leader 98.417 s; final car +30.067 s), ended at 132.483 s (7,950 frames), and had zero non-finite poses. The p95 of this mixed-speed diagnostic was 20.16 ms, not a standard-speed benchmark.
- Another task updated the live sim DLL during the release. Preserved the newer DLL and all original packaged assets; verified 24-car startup against it, then replaced only the viewer executable and symbols. Original shortcut launch passed after installation.
- Evidence and rollback: build/venue-endurance-20261210/.
