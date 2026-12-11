# Race Spectator: running gear and desktop video

- Replace the old capped rear exhaust panels. Crest has two side exits and
  Ridge one left sill exit; Flare has two round outlets in the center rear.
  Each metallic rim has a bevel and open bore down to a recessed dark floor.
  Preserve the afterfire rules, and bind the visible flame/heat direction to
  the moved exhaust outlet. Compare official photos, not road-model parts.
- Three separate 18-inch wheel meshes, each with their own spoke profiles,
  center-lock collar, valve, front/rear dish, ventilated brake surfaces, and
  slick shoulder/bead sculpt. Preserve the shared simulated tire radii, widths
  and wheel poses; these are shaped reference interpretations rather than CAD.
- In HELP or via F9, select 1080p, WQHD (2560×1440), or 4K upscaled. Native
  desktop mode is borderless; smaller modes use actual window sizes. 4K
  renders 3D at 66.67%, HUD at the output resolution, so no native 4K option
  is advertised. The selection is saved through Unreal's game user settings.
- References: [AMG GT3](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3),
  [Porsche 911 GT3 R MY26](https://racing.porsche.com/en-US/cars/911-gt3-r-2026),
  [BMW M4 GT3 EVO](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html).

### Verification

The Windows RTX 4060 Ti ran the Shipping build with the same 24-car replay
and staged camera from 6 to 12 seconds. 4K output at 66.67% gave 17.30 ms
median / 18.32 ms p95 frame time. Native-resolution 4K with the prior
settings was much slower in that test, not a universal rate. Resolution
switching was exercised through F9 in a real D3D offscreen viewport (native
window chrome was not part of the test).

For the running gear, test rays through all five model outlet mouths reach
the first internal surface approximately 105–109 mm behind the lip with no
painted body facet in the way. Verify 24 installed vehicles, 96 disc meshes,
and unchanged replay finish. The shiny ventilation stand-ins that protruded
through the disc faces were brought inside the disc; the holes behind
the spokes now show the brake disc and caliper instead.
