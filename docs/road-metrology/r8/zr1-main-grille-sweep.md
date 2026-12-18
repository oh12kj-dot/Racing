# ZR1 ZTK main grille upper sweep — analytic draft, not released

Separate from correction 36cd1dea, which keeps the lamp shadow off the leading bumper.
Do not qualify the combined build from a local contour alone.

Exact same-VIN reference is [ZTK near-axial photo 3411](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_IMG_3411-07144.jpeg).
In the 800-pixel working copy the outer painted body span is x51..750, excluding diveplanes.
Trace paint to the upper main opening, not the inner silver grille texture.
At x400 its y is 347. The five left/right picks are (366,343)/(435,342),
(331,341)/(470,335), (296,337)/(505,329), (268,334)/(533,327), and
(233,332)/(568,320). Their mean drops relative to the center are 0.644, 1.288,
2.003, 2.361 and 3.004 percent of body width. The absolute asymmetry is not
put into the symmetric model; camera tilt/estimate and lighting contribute.

The independent grille-only source candidate applies a smooth local-V decrease up to 0.40,
limited to the large central front aperture and decaying out of the upper half/center.
It leaves the lower lip, side intakes, lamps, splitter, and their actual envelopes intact.
The resulting sampled 2-D port coordinate determinant is positive and its extent fits
inside the existing housing tile. This does not certify painted normal quality or a native fit.

Software projection at the same approximate frontal focal/distance, using physical UE
23.76 mm filmback: relative upper-line RMS about 2.37% body width for the collar-only
prediction, 0.24% after the upper-grille drop. Independent exploratory checks use
[high oblique 17022](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v2025082012450811-17022.jpg)
and [low oblique 3317](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_IMG_3317-35429.jpeg).
These wheel-fit/occluded-registration views show directionally smaller same-column
lip error (22.65->15.86 and 30.43->23.04 pixels), not absolute reconstruction or
approval. The larger oblique lip height/curve mismatch remains visible in the projections.

Native plan: compare 36cd1dea alone to this additional upper-grille variant with fixed
camera, replay tick, sun, real lens shader and wheel control. Check that the stock W-shaped
seam does not return, that the cooling port and supporting webs have plausible clearances
and edges, and that the two measured 3Q directions improve, not just centered axial crop.
No updated renderer or desktop package was run for this patch.
