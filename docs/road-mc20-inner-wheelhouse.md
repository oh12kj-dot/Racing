# MC20 inboard wheelhouses: measured light-through correction

This does not reshape the visible fender or change tyre/vehicle physics.
A prior native side inspection (see R8 baseline) showed the opposing
painted flank visible as cyan sectors through both rims, especially
above the exposed disc. The outer molded arch return exists, but ends
in the open cabin-side space without a dark inboard wheelhouse panel.

### Exact coupe witnesses
- [Maserati closed side](https://www.maserati.com/content/dam/maserati/international/Models/mc20/exterior/01-desktop.jpg):
  use only the right-side car, the MC20 coupe. In the 1024x576 image,
  wheel centres are around (639,304) / (870,304); neither upper region
  inside the two rims continues the white side paint.
- [Maserati launch front 3/4](https://maserati.scene7.com/is/image/maserati/maserati/international/Models/my23/mc20/hero/mc20_hero_desktop.jpg?wid=1500&fit=constrain):
  in the 1500x844 canvas the front/rear near wheels are at
  approximately (694,503) / (1152,509). The dark recess surrounding
  rotor and alloy is separate from the continuous bright fender.
  It is not a horizontal board or a paint patch in front of the rotor.
- [Factory dimensions](https://www.maserati.com/jp/ja/news/maserati-new-era-super-sports-car-mc20-launched-in-japan):
  wheelbase 2700 mm; track 1681/1649 mm; front 245/35 ZR20 and rear
  305/30 ZR20. These are physical anchors; depth of the hidden
  liner is **not directly measurable** from either photograph.

### Geometry and limits (car body space, cm)
One shallow, dark, inset structural panel per wheel fits behind, not
on top of, the existing under-fender return. The old outer silhouette
is untouched. Front X +89..+192 and upper height 76 at X +135
(60 at the tapered ends); rear -187..-89 and upper height 78 at X -135
(61 at the ends). Lower height is 12.6 at the centre tapering up to
19.1 at its ends. Both panels bow inward by up to 0.94 cm: front
absolute Y <=54.4, rear <=62.4. A small built-in inboard bend replaces
the visible opposite skin, not the rotors, brakes, alloy or the outside
suspension opening. Panel depth is a conservative model fit, not OEM CAD.

**Rotation proof.** OE tyre size and the rendered radial profile
(including its 0.05 cm sidewall tolerance) support the clearance
check. The runtime wheel transform applies chassis-local yaw at
the default front 0.50 rad lock and leaves rear yaw at zero;
vertical suspension travel does not affect this lateral bound.
Analytical full-lock minimum panel clearances: front 2.57 cm, rear
4.75 cm. Over 1,801 visual wheel poses per wheel from ROAD seed
1812594824 at 20 Hz through 90 seconds: 15.24 cm front and 4.75 cm rear.
These bounds do not certify the original external fender or a claimed
factory material.

**Photographic direction check.** Use the existing independently
wheel-registered side and quarter camera candidates (1.17/3.13 px
RMS at the rims). Static nominal upper-spoke rays at 18, 20, 22
and 24 cm were swept through both wheel openings. Paths crossing the
original alloy barrel (25.26 cm bead plane outer radius) were
excluded, not claimed as panel hits. The molded panel intercepts all
tested remaining rays: side 440/440 front and 447/447 rear, 3/4
264/264 front and 45/45 rear (the small rear count reflects severe
foreshortening). This checks the local opaque surface; it is not a
pixel-color or native-render result. Native A/B side, 3/4 and a
high-steer/bump frame remain required for release.
