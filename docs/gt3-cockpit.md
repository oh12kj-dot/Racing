# GT3 cockpit and animated driver

The cockpit update replaces the old floating steering wheel, display, unoccupied bucket and harness with a fitted cockpit rig on all 24 cars. It uses actual bounds of the shipped cabin meshes, so the seat and column align with each of the three bodies without changing any vehicle collision or base assets.

- A clamped steering column connects the hub to the dashboard crossmember; the steering rim, paddles and controls rotate about the column, not the body origin.
- Display bezel and mounts, switch console, pedal faces, seat mounts and bolsters, a harness, helmet with visor, and gloves are real geometry.
- Steering is taken from the front wheel axle directions in the replay, independent of wheel spin. The arms solve from the shoulders to the wrists and hands, which stay on the steering rim. Upper body and helmet respond to smoothed recorded acceleration in the car's own frame and the head also looks toward the turn. This does not change physics, AI, the simulation DLL, or replay timing.
- In the desktop app, select a car and press I for the passenger-side cockpit view. I toggles it off; V returns to inspection, C picks another standard camera, A restores the normal director. The normal T-cam stays available.
- The generator at `tools/ue_python/build_gt3_cockpit.py` authors the vertex-painted cockpit material. A dedicated cooked package mounts alongside the unchanged venue and pre-existing GT3 effects. When that material is absent, the original interior stays intact.
- QA flags: `-SimAppGT3CockpitReport=<path>`, `-SimAppNoGT3Cockpit`. The scripted exterior inspection is `venueview:gt3sideN` (car number N). No physics writes occur.


## Desktop verification

The Windows Shipping executable was tested through the normal launcher with the reel of in-app camera controls, then the desktop shortcut was switched to that verified package. All 24 cars bound the cockpit. Visual checks covered all three body shapes, on-road wheel/hand motion, a driver seen from outside, and the unchanged brake lamp and afterfire. No simulation DLL, original venue archives, or simulation inputs were replaced. The 1,628-frame smoke run reported zero non-finite transforms and zero playback-starved frames.
