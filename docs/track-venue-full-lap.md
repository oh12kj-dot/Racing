
# Aoyama Ring: full-lap perimeter and sector run-off

- Both sides of the 4,139 m lap now use contiguous shared wall geometry. Existing barriers and pit divider stay in place, with smooth 80 m transitions where the pit outer wall is wider.
- The inside of the hairpin is too tight for a fixed offset. The inner-wall offset is capped against local curvature and limited to 0.10 m of lateral change per metre along the lap, in both directions. The wall stays outside the race surface. Existing advertising boards in the newly authored sectors attach to the actual wall rather than a copied offset.
- Added six shoulder strips: uphill sweeper, right and left of the crest complex, descending sweeper, lower bend and final approach. Each uses shared kerb geometry and asphalt/gravel grip. None changes the racing line or the track limits. The grass apron near the pit is exported to the tapered left outer wall.
- The collision system uses a bounding-volume tree over contiguous face ranges. Depth-first visitation preserves original face order for equal-time hits. The static geometry is 14 strips / 18,374 exported faces and 19,828 surface quads (including the pit overlays).
- Verification covers continuous joins (including S/F), clean racing-side clearance around the lap and sector wall impacts, plus previous pit, kerb and high-speed run-off tests.
- Follow-up: trackside terrain and scenery, and lifting low cameras whose view can be partly blocked by barriers.

- Installed the verified Shipping build into the existing desktop shortcut target once it was no longer open. All 23 targeted tests passed; a 24-car race reached the chequered flag in the staged build. The installed shortcut launcher booted successfully, and packaged car assets are unchanged. Backups and test captures: build/venue-full-lap-release-20261210/.
