# Road Sport: surface, hardware and cabin revision

The baseline for this revision is 01e414d0: five original procedural coupes.
The release inspection used 30 native captures (three-quarter front, profile,
three-quarter rear, head-on, straight rear and passenger for each family).
Manufacturer photographs are the external references, not the diagnostic
triangle renders. See the [Supra, Z and Mustang reference table](road-three-photo-audit.md)
and [M2 and Cayman factory photographs](road-m2-cayman-audit.md). For the
fastback screen, compare the [Ford US dash](https://www.assets.ford.com/adobe/assets/urn:aaid:aem:bf2688d8-c721-4f9a-9e4f-0f50cd0f99b5/as/26_FRD_MST_61008.webp).
For 718 rear glass, quarter and caliper placement the GT Silver factory
photos were used, not racing-body or Boxster shots. Reference trim, age,
steering side and lighting can differ; none of the photographs, logos,
scans or CAD assets are embedded or redistributed.

## Defects and changes

- A90: the old smoothstep longitudinal draw-in could reverse neighbouring
  sections on the short front overhang (maximum slope 1.5 times draw/run).
  Bound the new power-law derivative below 1 and bias the grille returns
  outwards. Change the six projector cups, hood line, aperture sweep,
  shoulder and heater shelf; build a separate horizontal tablet layout.
- RZ34: lower the bright centre of the thick glass bands, preserve the
  earlier continuous grille, curve the projector cassette into the wing,
  and return the upper hatch reveal to the pillars. Make the triple
  gauges readable and fit a tiled road head unit and a sewn blue fascia.
- S650: change the upper opening, split the rear into three moulded
  chevrons per side rather than pairs of glowing rods, and bridge the dark
  valance into the rear corners. Use separate framed centre vents and a
  drive-settings page on the wide display.
- G87: curve the tile shoulders around the optics, add bonding borders
  and a painted surround to the previously edge-to-edge backlight, fit
  a three-dimensional projector and bevels, trapezoidal end vents,
  upholstered door top and shaped passenger fascia.
- 982: keep the optical units laid back on the wings; place the projector
  and four reflector cells below a conformal cover. Reprofile the hatch
  header and lower side returns, raise the centre vents into shaped cowls
  and fit the stopwatch cradle, glove-box recess and seat inserts.

The five use derived profiles, not an imported car. Door mirrors use a
moulded cap, sealing step and dark reflective inset, not camera feeds.
Pedal-driven brake layers stay separate. Only the Road clear coat and
laminated glass need a recook. The broad sky/ground term compensates for
missing environmental return and is not a measured BRDF or a rendered
reflection of objects. Stock GT3 reflector and cover materials are reused
without changing GT3, Formula or daylight headlight state.

A common axle builder reads each family's visual dimensions. The rims use
hollow barrels, forged sections and inset five-bolt hardware. The brake
calipers follow hub travel and the axle direction, not the spinning wheel
rotation. Disc radius, caliper finish and casting sections are visual
approximations. No changes to solver, steering, order, tyres or brake input.

## Checks and limits

CPU triangle check at this stage: 155,784 / 147,278 / 163,582 /
180,474 / 177,562 triangles (family order above), no non-finite
coordinates, collapsed shading normals or zero-area exported triangles.
The export includes one vehicle per family, wheels, unlit lamps, interior,
steering, helmet and readout; excludes runtime arms and lit brake insert.

Use the five native passenger views and all five rear profiles after
rebuilding. In motion, verify calipers stay fixed at the carrier while
spokes rotate, and rear inserts brighten and extinguish with the pedal.
The CPU geometry export checks finite coordinates, normal magnitude and
triangle area, not the material graph, steering or image quality. Sizes
and glazing are not calibrated to automotive tolerances. Aperture radii,
panel gaps, real upholstery patterns, interior lettering, actual mirror
feeds and infotainment software are not OEM matches. Camera and headlamp
photometry, paint thickness, tyre markings and unobstructed clearance
through all suspension positions have not been measured.
