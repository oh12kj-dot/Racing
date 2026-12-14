# Road Sport nine-car integration

## Scope
- Stable family identifiers 0–4 stay in place. The nine-model grid keeps 24 cars,
  five laps, dry tires and no mandatory stops. Rust owns slot assignment and pace
  ranking. The app uses the one FFI order for artwork, chassis packaging and sound;
  no body or sound is chosen by slot modulo.
- New production references: R8 Type 4S V10 performance quattro and R35 2024
  Premium (left-hand-drive cockpits); FL5 Type R and manual ZN8 GR86 RZ
  (right-hand-drive cockpits). Keep competition cars and NISMO trim references
  separate. Use the specified wheel packages in the physics record.

## Sound sources and limits
The built-in voices are synthesized, not automotive recordings. Engine layout and
configuration were checked against the manufacturers; resonances, gain and
spatial response are estimates. There is no claim of sound equivalence without
controlled actual-camera listening and a native A/B.

- [Audi R8 press kit](https://www.audi-mediacenter.com/en/the-audi-r8-until-2024-updated-dynamics-for-the-high-performance-sports-car-11734/download#page=11):
  naturally aspirated 5.2 V10, common-pin crank. Alternate 54/90-degree ignition
  gap in the two-crank-turn sound cycle. The firing-order bank coloration and
  road exhaust/compressor response are approximated.
- [Nissan GT-R Premium press kit](https://usa.nissannews.com/en-US/releases/2024-nissan-gt-r-press-kit):
  VR38 twin-turbo V6 with rear transaxle, separate profile from the Nissan Z.
- [Honda Type R development, sound section](https://www.honda.co.jp/factbook/auto/CIVIC_TYPE_R/202209/220901_CIVIC_TYPE_R.pdf#page=32):
  FL5 inline-four and load-dependent sound; no manufacturer audio or exhaust
  control software is redistributed.
- [Toyota GR86 launch](https://global.toyota/en/newsroom/toyota/36247827.html):
  naturally aspirated FA24 boxer four; no turbo layer or GT3 sample reuse.

## Qualification checklist
1. Headless torque share and allocation tests; exact existing GT3/Formula
   parity and matched venue flags. Confirm model count, every family and 24
   starters through the native menu. Check actual checker classification versus
   physical lap counters. Track late contact, DNF, clear-road low speed and passes.
2. Reuse the same launch replay frame and camera poses in native graphics tests.
   Check front, side, rear and both visible areas of the real passenger view,
   right/left drive, steering/driver linkage, clearance, brake lighting and
   Aoyama placement. Use matching manufacturer references including trim/angle.
3. Collect real viewport and frame-time results at 1080p and any further
   performance claims at an explicitly verified native resolution.
4. Use tools/road_new_family_audio.py to verify native per-family sound routing,
   non-silent output and sample metadata with no audio-device playback. A working
   model and a spectral result do not establish real-world voice fidelity.
5. Do not publish just a partial Build. Integrate signed-off assets and tests
   into the current master line; verify the same executable/solver and fixtures;
   normal push; confirm master parity and shortcut package stamp.
