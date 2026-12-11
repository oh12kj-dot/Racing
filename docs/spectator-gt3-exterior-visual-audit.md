# GT3 exterior visual QA and remaining differences

The images that establish the regression are the previous shipping stills
m3_pipe1.png, m3_pipe2.png, m3_pipe3.png under
build/gt3-sunwork-20261211/visual-final, before this repair. They showed a
bowed or missing-looking strip in the paint and dark triangular fragments
beyond the boundary expected for the exhaust opening. A centreline ray alone
cannot verify that region. The double- and one-sided GLB raster projection of
the same part did not show the giant rectangle, so it was not established to be
an intentional old square mesh still on the car. This repair changes both the
bad cut topology and the local Nanite representation rather than claiming
the engine-specific part of the original regression was proven.

## Match IDs and observable changes

| Family | Compare with | Change and review criterion |
|---|---|---|
| Crest | AMG factory left view and photographed right view | Replace front-fender hole with small flush oval under the mid-door area, mirrored. Confirm adjacent painted rockers run continuously in direct and oblique views. AMG livery and exact number/shape of rocker slots are not replicated. |
| Flare | Porsche 2026 rear/three-quarter factory photo | Close twin round thin lips under rear centre and low wide capsule-shaped throat. Preserve visibility from the side and avoid a bright independent cosmetic frame. Production diffuser, rear fender and pipe spacing are photo approximations, not measured CAD. |
| Ridge | BMW factory right rear quarter versus closed left flank, 2021 hardware detail for the rough layout | Move single pipe to the right below an upward tapering fender channel. Confirm the entire surround is open/recessed, the other side closed, and no dark bites outside the designed opening. No claim of 1:1 titanium wrap, bolts or air outlet profile. |

The original exterior front and rear QA renders also show these noticeable
differences from the factory references:

- Crest front: recognizable vertical grille and elongated optics, but bumper
  surrounds and lower side vents are angular; exact mesh depth and inserts
  differ. Rear: distinct narrow lamps and sports-car wing layout, but the
  lower diffuser and vent fascia are still too flat/simplified versus the
  real car. Do not conflate those offsets with the repaired cut.
- Flare front: circular optics and 4 modules read distinctly, but small round
  projection mapping is still simplified, with visible lens thickness and
  exaggerated bright hood/fender trim in direct sunlight. Rear wing now
  uses top mounting; production rear channels and wing endplate shapes remain
  approximate. Physical hood shut-lines and wheel/body fit should stay coherent.
- Ridge front: angular twin kidneys and narrow optics read correctly for the
  family; broad kit bumper, intake/core shapes and fender louvers depart from
  factory geometry. Front three-quarter and opposite flank shots must show
  camera and mesh symmetry separate from deliberately asymmetric right heat
  recess. Rear now has top wing stays rather than under-wing poles.
- Shared: windows, mirror housings/stems, glass edge seals, brake hardware,
  livery markings and wheel section details are stylized; check for accidental
  visible/intersecting components rather than declaring unchanged appearance
  a geometrically exact replica.

## Primary references

- [AMG GT3 factory left side](https://customerracing.mercedes-amg.com/media/images/a6784c00da085869d9077429b89c52bc5c6457bd-1920x1080.jpg)
- [AMG GT3 vehicle gallery](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3)
- [AMG GT3 opposite-side original auction inspection photo](https://bringatrailer.com/wp-content/uploads/2023/11/2019_mercedes-benz_amg-gt3-evo_mercedes-11-51893.jpeg)
- [Porsche factory 2026 rear photograph](https://res.cloudinary.com/dmwcbhehi/image/upload/w_1400/02_Bildergalerie_911_GT3_R_hx79ij.jpg)
- [BMW EVO factory right exterior with vent and pipe](https://www.bmw-m.com/content/dam/bmw/marketBMW_M/www_bmw-m_com/fastlane/motorsport/M4-GT3-EVO/2025/bmw-m4-gt3-evo-hd-08-2.jpg)
- [BMW EVO factory left exterior without an exhaust](https://www.bmw-m.com/content/dam/bmw/marketBMW_M/www_bmw-m_com/fastlane/motorsport/M4-GT3-EVO/2025/bmw-m4-gt3-evo-hd-05-2.jpg)
- [Photographer's BMW hardware close-up on production base GT3, not EVO](https://commons.wikimedia.org/wiki/File:M4GT3_Exhaust_detail.jpg)

## Shipping candidate review

The first corrective candidate was inspected offscreen in D3D in direct and
oblique close-ups for each family. The unexpectedly large dark rectangles and
triangles outside the exhaust apertures no longer appear. Both observed Ridge
right views show a continuous lower pipe and tall duct. The original tan band
is reflected surroundings (its path and shape vary with camera and the number
panel also shows the same surroundings), not an intentionally modelled cut.
Paint reflectance work is a separate correction and should be checked at all
angles, rather than hiding the problem by choosing a dark shot.

The first corrective candidate still revealed an old white radial star in
the low rear fascia, most noticeable in the Flare oblique close-up. A camera
ray intersects rear_valence first, 13–15 mm ahead of the underlying body;
the actual underfloor diffuser is farther inside. The next candidate changes
that fascia to a continuous horizontal-band surface and matte shroud material;
it also uses darker, rougher inner pipe faces and a flat soot-dark floor.


The final polish candidate was viewed at unchanged direct/oblique port
cameras, plus front and rear three-quarter across all three families. No
original rectangular/triangular paint bites were seen in those shots.
For the Flare oblique camera, an invariant crop of the previous white-star
region had 9,816 near-white neutral pixels in the first corrective render
and zero in the polished render (17,325 pixels total, same camera and
color thresholds). A modest differentiated center shadow remains; the old
white fan is no longer visible. Finish is still a stylized model; exact
glass seals, aero vent cutouts and OEM diffuser internals are not claimed.
