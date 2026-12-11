
# Aoyama Ring main-straight facilities

The main straight has twenty-four numbered pit garage modules (from existing pit boxes), two seven-row covered grandstands, and a start/finish checker stripe with a five-lamp gantry. Garage foundations sit behind the outer pit barrier; the pieces are presentation-only and the shipped simulator and track inputs are unchanged. The start lamps advance on the recorded tick and switch off when the published race clock reports green. The visual timer therefore also works when pausing and seeking.

Long building fronts and backs are indexed as optional sight obstructions for the regular broadcast camera. The overhead beam of the gantry is not treated as a wall. A scripted-only venueview command is for reviewing the scene; it does not change the viewer's normal camera controls.

Acceptance: use the Shipping binary with -SimAppFacilityTest; check the main-road and pit clearance of footprints; compare the same gantry before and after green and the existing pit exit framing; preserve the original packaged car assets and simulator DLL; verify the desktop shortcut opens the revised application.


## Road marking follow-on

Eight corner approaches get twenty-one pre-corner 50/100/150 m boards (fewer where turns are closer) and worn twin rubber tracks. Distances reference authored turn-in stations; they do not prescribe braking. No new colliders and no change to tire grip or track limits. The scripted road camera tests the hairpin approach; -SimAppRoadDetailTest checks mark widths and spacing.

- Installed the combined display-only Shipping build at the original desktop shortcut target and verified the real launcher. Existing simulator and asset hashes match the previous release. Verified green tick 120 (first published at sim tick 121), red/off screenshots, footprint clearance and the corrected 50 m hairpin label in the final build. The startup and presentation checks passed; this release check did not rerun a full race to the finish. Captures, geometry checks and rollback files: build/venue-facilities-release-20261210/.
