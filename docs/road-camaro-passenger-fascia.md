# Camaro ZL1 1LE 6MT: passenger fascia and outer air register

Scope: 2024 sixth-generation ZL1 1LE, original manual, left-hand drive.
The passenger-side instrument-panel mounting and opening are the only
geometry changed. The central twin outlets, infotainment, driver-side
cluster/vent hardware, hand positions, shifting, C8 cockpit, and all
exterior geometry keep their current paths.

## Evidence

Primary photographed control is VIN 1G1FJ1R69R0118333, with the manual
transmission and factory 1LE confirmed in the attached sticker and photos:

- [Seller's exact-trim gallery](https://carsandbids.com/auctions/3RD5OjOR/2024-chevrolet-camaro-zl1-coupe).
- [Same VIN dash from driver-side three quarter](https://media.carsandbids.com/cdn-cgi/image/width=1800,quality=70/941a395f1dd7273bcac4d8eed51f7b153bb27da2/photos/interior/rMpOn85o-l8hIHHV.jpg?t=177619907328).
- [Same VIN side, driver's door open](https://media.carsandbids.com/cdn-cgi/image/width=1800,quality=70/941a395f1dd7273bcac4d8eed51f7b153bb27da2/photos/interior/rMpOn85o-n6L4nfi.jpg?t=177619907328),
  and [same VIN 6MT central register close-up](https://media.carsandbids.com/cdn-cgi/image/width=1800,quality=70/d9b636c2ec84ddc3bc7f2eb32861b39bdd5f9683/photos/interior/rMpOn85o-FVxybye/edit/-xEJS.jpg?t=177672082877).
- [Another 2024 6MT photographed from passenger door](https://bringatrailer.com/wp-content/uploads/2026/08/IMG_1647-scaled-copy-2026-09-02-y36-73608.jpeg?w=1536):
  same dashboard architecture in reverse perspective; not claimed to be
  the 1LE and not used to set its colors or trim.
- [Chevrolet owner's instrument-panel diagram, page 4](https://www.chevrolet-jordan.com/static/pdfs/24_chev_camaro_om_en_us_i_meo_85536898_2023aug04_hi.pdf#page=4):
  locates central and outboard outlets. This is secondary layout evidence
  from the manufacturer, not a dimensional template.

The shipped afbbe702 true passenger frame shows a blank, nearly planar
gray dash front and a thin free trace, with no circular outer drum. The
largest difference is structural: the 1LE passenger face is a formed
sweep. Its carbon insert descends from behind the screen into a broad
cove and climbs out at the outer register. A padded rounded underside
separates the face from the glove box and the knee space. The classically
round right-side outlet is visible in both the exact trim and other 6MT
views. It is not a third central outlet or a decal.

### Projected landmarks (same VIN 1800 x 1200 frame)

Coordinates are approximate hand-picks / perspective, not measurements
of hidden depth. Moving from center bezel right edge to passenger jamb:

- Inner surface emerges behind the screen at x≈1190..1205. Outer end
  turns into the dash side at x≈1575; the top line rises outward from
  around y≈371 to y≈343 (roughly 4–5 degrees in this projected shot).
- Visible center-to-outer lower carbon edge rises steeper, about
  (1209,610) to (1574,482), or ~19 degrees. It slopes toward the right
  outlet rather than terminating in a wide regular rectangle.
- Passenger register apparent axis/reference center ≈(1520,412).
  Ring occupies x≈1476..1571 and y≈358..470. Its 95 x 112 px elliptical
  silhouette is perspective evidence for a nominally circular outlet.
- The near-driver center vent center-to-center spacing and side vent
  projected eccentricity are pose-specific. Do not infer absolute
  physical diameters from these without a known camera solution.

### Authored fit

A single continuous buck replaces the passenger piece of the front
dash. Padded lip and dark exposed-composite insert share the same
geometry and never overlap. The centerward and door ends taper and
the shallow cup bounds toward the cabin. A measured near-round opening
is removed from the fascia, with a fitted curved rim, true recess,
vanes, nonreflective baffle, small actual adjuster, and retained
glove-box volume. The new rim's lateral sampling is 11.02 cm before
perspective, with 8.31 cm vertical envelope (8.58 cm local tilted
vertical chord). The 4,097-point cut sweep has positive minimum edge
margins of 0.0255 width and 0.109 height in parameter space. Hidden
depth, floor return curvature and finish are original interpretation.

No reference images, logos or borrowed meshes are shipped. No claims
of entire-cabin or factory assembly identity are implied. Real player
passenger and oblique views, plus same-camera unrelated vehicle
controls, are the acceptance gate before any installation.


## Native same-scene validation

Same Development executable with a stock-reconstruction test switch:
8 + 8 native DX12 stills at an actual 1920 x 1080 viewport/render.
A race-time-1 s real passenger eye, mouse-look right, a source-oriented
driver three-quarter and a tight passenger-side close-up confirm the
new recess and the trimmed hood edge. A 12 s actual passenger frame
confirms the structure remains visible while the vehicle moves. The
dedicated under-dash fixture was underexposed and was not treated as
affirmative low-clearance evidence. No clipping was seen in the lit
obliques. C8 and DB11 same-cabin controls retain their geometry; their
lower-half per-channel (difference >15) noise crops had only 98 and
216 of 829,764 pixels, versus 18,898 for stock-to-new Camaro passenger.
The old tight central assembly, deep gloss across the actual dash
spear and shape inside the driver-side register remain outside this pass.
