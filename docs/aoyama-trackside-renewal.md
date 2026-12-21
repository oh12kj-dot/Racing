# Aoyama Ring | surface, structures and horizon

Aoyama remains a fictional venue. No photograph, real track mesh, sponsor mark or
third-party texture is imported. These are observational design references; the
native surfaces, station survey, world-space material maps and art are ours.

## Before editing: repeatable cameras and observations

Release 146947c7, shortcut flag -SimAppVenueWalls, seed 1812594824, GT3 5,
paused at race t=1 s, HUD dismissed. 38 dry and 17 rain viewpoints at native
1920x1080, 13 per weather at native 3840x2160, both primary/secondary scale 1.
Compare these against references at similar sight heights; the lens, topology,
weather, pit layouts and grading differ, so these are not registered overlays.

* [Fuji official track photos](https://www.fsw.tv/freeinfo/041972.html):
  [100R](https://www.fsw.tv/freeinfo/images-cms/sales_100R.JPG),
  [Dunlop](https://www.fsw.tv/freeinfo/images-cms/sales_dunlop.JPG),
  [Advan](https://www.fsw.tv/freeinfo/images-cms/sales_advan.JPG) and
  [8 corner](https://www.fsw.tv/freeinfo/images-cms/sales_8corner.JPG).
  Compare fast, edgefast, railclose, hairpin and back. Continuous woods with
  irregular skyline, not uniform individual trees; metal and ground abutments
  are distinct. Brown and green should not meet as bare material swatches.
* [Fuji resurfacing report, first page](https://www.fsw.tv/freeinfo/pdf-cms/b7ab64c574722ff8732bfa7bfd52f85581fe6934.pdf#page=1):
  compare smokeview, gate, edgelast. Old and fresh binder vary by paving
  pass; aggregate, braking rubber and short repair seams read at different
  distances. No sharp pair of tyre lines down the whole course.
* [WEC 2024 press guide, Fuji p. 28](https://press.fiawec.com/assets/fileuploads/65/c1/65c100dd9343f.pdf#page=28)
  and [Fuji in the rain](https://www.fiawec.com/en/news/rain-doesnt-deter-passionate-japanese-fans-at-6-hours-of-fuji-9-photos/5504):
  compare on, live, pitcrew, garage-overview. The service pad, divider
  and active lane need distinct materials and paint. The pit wall needs
  a visible mechanical connection to timing boards. The original small
  black board backing reads as unsupported, not an actual air gap.
* [Suzuka facilities](https://www.suzukacircuit.jp/gp-office/pdf/suzuka_circuit_Facilities_Paddock.pdf#page=15),
  pages 9, 11, 13, 15, 22, 32: compare garage-low, pitcrew, gate. Bright
  frames and recessed light bands under shaded canopies; short grid marks;
  grounded, open bays. The original straight modules stand at 15 m intervals
  in track coordinates but the bent apron actually spaces their fronts
  11.76 to 17.99 m apart; at the back 10.61 to 19.06 m. Fixed-width modules
  overlap or separate. The original checker is lit from underneath. Stand
  braces were modelled as 0.042 cm half-width rather than 4.2 cm.

## Plan / exit criteria

1. Keep the simulation, sight lines, kerb contact mesh and native world texture
   scale. Vary binder and service concrete by splitting existing triangles;
   add wear and drains without rails or changes to tyre decisions.
2. Seat the building to its surveyed frontage, reconnect the timing boards,
   light the interiors passively, clear the approach for crews and replace the
   flat start bridge. Keep all five starting lamps under the race controller.
3. Break the sparse, uniformly scattered backdrop with clusters in clear areas;
   avoid new collision, dynamic lights, per-frame updates and camera changes.
4. Compare the 81 views again including dry/wet and 4K, run paired native live
   timings on the same machine and inspect the packaged menu, startup, grid
   and pit assets. Exclude the pre-existing deliberately inside-structure
   acoustic-canopy probe from visible-track claims; report limitations.
