
# Aoyama Ring: scenery and camera clearance

This is a presentation-only pass. The existing course frames, pit and wall inputs, vehicle packages and simulator DLL are carried forward unchanged.

- Build a deterministic 14 m terrain grid under and outside the track, with rolling hills and clustered low-poly trees away from the racing corridor. Near the course, use an elevation envelope from the existing road to keep the landscape below the track, pit, and run-off meshes. Nothing in this scenery is a physical collider.
- Reuse the rendered wall top data, including an allowance for hoardings, for line-of-sight checks. Query wall segments in nearby spatial cells and sample hills along the shot. Raise an obstructed trackside/chase shot only as needed, easing down after clearance; if a high lift is not useful, use a closer view of the same car. Onboard remains unchanged. Normal operation uses the existing shortcut flag; -SimAppNoVenueScenery and -SimAppNoVenueSight aid A/B checks.
- Verification: the packaged -SimAppVenueSightTest and -SimAppDirectorTest checks, full-lap terrain clearance against the centreline, both white lines and all pit/venue surface vertices, plus the same pit-exit shot at 7.5 seconds before and after.

- Published into the existing desktop shortcut target (the original launcher, car packages and sim DLL were preserved). The same 7.5-second shot went from a curtain of wall to a wide view of the three-car group. The installed shortcut launcher ran successfully. Before/after captures and rollback: build/venue-scenery-release-20261210/.
- Release acceptance for future work: the user watches only the desktop version, so a staged preview alone does not complete the task. Update the existing desktop shortcut target and verify startup.
