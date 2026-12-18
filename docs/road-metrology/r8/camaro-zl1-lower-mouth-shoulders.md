# 2024 Camaro ZL1 1LE lower mouth shoulders

Isolated analytical follow-on to the formed front fascia, not checked in a native
render or release package. Uses the same exact [VIN 1G1FJ1R69R0118333 gallery](https://carsandbids.com/auctions/3RD5OjOR/2024-chevrolet-camaro-zl1-coupe)
and [nearly axial front photo](https://media.carsandbids.com/cdn-cgi/image/width=2080,quality=70/d9b636c2ec84ddc3bc7f2eb32861b39bdd5f9683/photos/exterior/rMpOn85o-AfH1wDC/edit/a-ua-.jpg?t=177672268042).
On the 800-pixel working photograph, red-to-neutral paint boundary picks were:

| Source y | Left edge x | Right edge x |
| ---: | ---: | ---: |
| 325 | 194 | 607 |
| 339 | 186 | 615 |
| 352 | 185 | 619 |
| 366 | 187 | 617 |
| 379 | 189 | 615 |
| 393 | 193 | 611 |
| 408 | 197 | 606 |
| 425 | 202 | 601 |
| 434 | 205 | 598 |

In the previously pinned approximate axial camera, the formed mouth tapers too
abruptly into the lower corners, with 12.85 px RMS over these edge picks. Extending
the mouth shoulders where the photo requires it and making its corners mildly more
rectangular, while keeping the press surface, center, vertical bounds and lower lip
unchanged, gives 4.88 px RMS in projection. Width of the fitted aperture still
undershoots at some rows; the nearly axial source retains left/right asymmetry
from limited camera alignment. The projected upper/lower extrema are about
314.72/452.80 px versus 314.72/452.76 before. Minimum separation from the existing
half-width tile border is .0144 normalized. The lateral form is monotonic for
each fixed height. The lamps, 1LE mail slot, adjacent cooler apertures and side
surfaces are unchanged.

Before integration, compare fixed axial and oblique native screenshots, inspect
both lower corner transitions and real honeycomb visibility, and recheck that the
opening's enclosing body bridges have no cutouts. Do not infer a change to
vehicle physics or photo-real identity from this small analytic improvement.
