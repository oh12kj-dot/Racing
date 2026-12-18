# ZR1 ZTK: front bumper, not just the grille line

## What was wrong
On the reference the painted brow has one continuous lower edge. The two diagonal, body-coloured buttresses grow from the chin and terminate at a dark spanning vane. In the old mesh the entire fascia was constructed around three individual rounded holes. Their painted webs extended all the way up. A fourth-power end roll swept the outer brow back too little. The nominal front edge of the carbon splitter was sampled at `Nose-11`, **behind** the painted lip. Correcting only port outline or shading could not reverse that depth error.

## Photographic controls
Use the original images at the four working sizes in [the survey](zr1-ztk-fascia-survey.json). These are photographs of the same 2025 ZR1 ZTK, not Corvette Z06 or pre-ZTK marketing renders:

* [High front three-quarter, 839 x 559](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v2025082012450811-17022.jpg)
* [Lower oblique, 840 x 612](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_IMG_3317-35429.jpeg)
* [Almost frontal, 840 x 582](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_IMG_3411-07144.jpeg)
* [Reserved side view, 839 x 559](https://bringatrailer.com/wp-content/uploads/2025/08/2025_chevrolet_corvette-zr1_334_v202508201245084-17076.jpg)

The first three camera poses and homologous landmarks were fitted jointly, with known wheelbase (272.3 cm), project front/rear track and outer rim diameters, symmetric lip/lamp pairs in the near-frontal view, and a weak overhang prior. These approximate styling/wheel controls are not a calibrated scan. A second pass sampled the unbroken upper paint/dark boundary at absolute lateral stations 0,12,...,84 cm. Extending a crease behind an occlusion is not an observation. The fourth camera was established from wheels and lamp points only; no bumper vertex was fitted to it. The far lamp edge can be ambiguous even on an unobstructed side photo. Only use that angle as an independent shape check, not as proof of exact intrinsic calibration.

| Measurement | Photo estimate | Previous geometry | Revised source mesh |
|---|---:|---:|---:|
| Horizontal sweep, centre to near outboard upper corner, from transverse plane | about 29° | 13.0° | 28.3° |
| Upper shoulder vs centre, X (positive is forward) | about −46 cm | −19 cm (approx.) | −45.5 cm |
| Upper shoulder vs centre, Z | about +8 cm | not a continuous rim | +9.9 cm |
| Splitter centre vs upper brow centre, X | about +4 to +5 cm | −12.4 cm | +4.3 cm |
| Signed rake from vertical, centre brow to splitter, toward front going down | about +9 to +10° | −19.1° | +8.8° |

At fixed fitted cameras, 320 seeded re-picks with a 2.5 px Gaussian perturbation yield 5th–95th percentile ranges of 28.1–30.1° for plan sweep, 6.4–14.0° for centre rake, and +3.0…+6.5 cm for splitter lead. These are **click sensitivity**, not confidence in true dimensions: unknown lens distortion, camera pose, tyre load, splitter edge thickness and scale can move the answer further. The two near-frontal buttress ridges appear about 27° and 24° away from *image vertical*; these are not longitudinal rake or inferred physical fin inclination.

## Geometry and scope
* One driven press deforms the deck, end, returns and optical seats together. After the wheel-opening return the front shoulder sweeps aft, with a distinct advancing knee/low cheek; a smoothly capped lateral die avoids folding the outside wall.
* The opening now has a continuous upper edge, rolled black brow, a separate recessed core, coarse open centre hexes and side radiator fins. Neither the fins nor the black vane paint over a filled panel.
* Two finite-thickness tapered buttresses seat inside the sill and the actual crossing-vane ellipse. There is clear air above them. The outboard blade attaches at the *current* lateral press (0.48 cm root overlap), not to the previous fixed location.
* The splitter bridges beneath the chin and projects forward. No suspension, chassis collision, other vehicle or rear end is changed.

## Repeatable checks and current limits
From a VS x64 Native Tools prompt, run `python tools/audit_zr1_ztk_fascia.py`. Alternatively pass a C++17 compiler with `--compiler`. This compiles the actual production skin, press, longitudinal and transverse interpolation, port and splitter methods against a small scalar/vector/mesh adapter; it does not invoke the engine or link shaders. `--dump filename.txt` preserves triangles, positions, normals and source checkpoints for independent inspection. The comparison is frozen against the **previous analytic three-hole variant a289623d**, not asserted to be the current desktop build.

| Common five registered landmarks, RMS in each source photo's original working pixels | Before | Revised |
|---|---:|---:|
| High three-quarter | 40.88 | 5.79 |
| Lower three-quarter | 34.76 | 5.42 |
| Almost frontal | 25.26 | 6.00 |
| Side (held out from shape fit) | 26.46 | 9.39 |

Seven actual C++ geometry landmarks are independently sampled; five have valid historic counterparts. In particular, the held-out side upper outer corner still misses the picked point by about 13 px, so this is **not** a claim of perfect matching. The directly compiled bumper/splitter geometry has 7,370 source vertices / 10,630 nondegenerate triangles. The 175 direct C++ skin samples agreed with the independent numerical press evaluator to <0.0001 cm.

Additional local checks, not collision proofs: densified mesh against both forward lamp skin and conservative 2.64 cm rear bucket, minimum sampled clearance cheeks 12.57, cross-vane 17.06, fins 19.20, splitter 40.23 cm; outboard blade to swept front tyre cylinder at 141 steer angles from −35 to +35°, 2.34 cm. Deck, end and side panels were checked on separate parameter grids: no new signed surface-normal reversals. Interior projected coordinates of the original round die collapse onto the fillet and are not a volume invertibility certificate.

## Separate engine/render acceptance
Before a desktop promotion, freeze the 24th ROAD model in a single replay, and render both archived and candidate modes from the same high, low, near-frontal and reserved-side cameras plus wheel, occupied-cabin and an unchanged-car control. Fail a view if another vehicle, wall, panel or framing hides the markers, if the rim reference registration is grossly wrong, or if resolution/frame/pose differ. Do **not** infer success from a clean compile.
1. On the native frontal and both observed obliques, the actual silvery brow should connect across the face. No W/scallop inward between the lamps, no three painted vertical jambs, no black paint masking solid geometry. A screen-space witness should retain the correct central drop (source near-axial +2.0% of body width at ±15% width; require correct sign, roughly 1–3%, not equality to a mismatched camera).
2. At the wheel-calibrated side check the splitter must project *forward*, not rearward, with the outer upper corner pulled back. Require common five-point image RMS <=12 px in source coordinates and >=40% reduction against the uncorrected geometry once projection/registration is valid. Retain individual residuals: no feature >16 px in the side control without explicit re-review. Do not tweak this camera after seeing the bumper.
3. Inspect the fast side/shoulder crop for an above-vane hole interrupted by a painted strut, an exposed open end, a floating root, lamp/cladding clipping or a tyre intersecting the outboard blade. Reject any persistent visible gap between fin and sill/vane as well as any obvious penetration into lamp lenses or tyre. The unchanged car and cockpit are controls, not proofs of exterior fidelity.

Separate candidate only until these views pass. An occluded side, a moving external benchmark or missing independent camera is **unverified**, never a pass.


## Optical seat follow-through and independent photographs

The new shoulder changes the world coordinates represented by the developed hood station. Carrying forward the old bonded light tip at developed (211 cm, |u|=.361) put it **46 px from the actual tip in the fitting frontal photo**. Moving only the tip, without re-stamping the adjoining paint, introduced folded surface normals and was discarded. The production part now cuts the complete, bilaterally mirrored aperture at measured longitudinal stations obtained by reconciling the inner and outer visible edges in three photos; its final point is (224.5, .466). The surrounding paint, polycarbonate, bucket, seal and inner guide follow this common continuous carrier. The actual mesh tip is at (207.49, -43.22, 57.36) cm in the axle-midpoint frame.

Actual previous vs revised apex-to-picked-point discrepancies in the three fit views are 30.8/16.0/39.3 vs 0.3/0.9/1.0 working pixels, **not validation**. The previous side camera used lamp endpoints in its pose: it also cannot validate this change.

Two **additional actual photos of the same car not used for lens or bumper fitting** were sealed as measurement checks. On each the visible point is the *forward sharp tip where the black polycarbonate seal meets the paint*, not a projector centre or chrome glint. The working images are 839 px wide. Their cameras use front/rear rims, bonnet badge, door-intake point and A-pillar feet independent of lamp and bumper pixels. [Stored picks, feature projections, original URLs and camera registrations](zr1-ztk-optical-apex.json).

| Independent view (file ending) | Previous | New bumper with previous lamp | New physical aperture |
|---|---:|---:|---:|
| [05898, low three-quarter](https://bringatrailer.com/wp-content/uploads/2025/08/334_V202508201245082-05898.jpg) | 41.4 px | 22.2 px | **21.8 px** |
| [05938, lower front-biased](https://bringatrailer.com/wp-content/uploads/2025/08/334_V2025082012450812-05938.jpg) | 32.5 px | 28.7 px | **3.8 px** |

The first held-out case is **not a close match**: most of its improvement already comes from the bumper. It remains outside the suggested 12 px threshold. A-pillar registration errors up to 12.2 px on that shot, the foreshortened outer rims and input photograph projection prevent attributing all 21.8 px to a particular 3-D axis. The same evidence cannot certify every optical housing detail. Confirm stock/candidate native views separately at pinned replay frames.

The portable witness also generates the actual front deck, bonded lens sheet and guides (it intentionally does **not** substitute a fake projector). The issued shell has 2,208 vertices and 3,432 nondegenerate triangles. Pole normals at collapsed aperture ends may be zero; the active outward vertex normals must point above the fender plane and agree with the engine's deliberate clockwise triangle winding. A separate 101 x 81 forward-deck finite-difference grid must keep positive projected area. This rejects an earlier locally folded tip-only experiment that would otherwise have scored better on a single photograph.

To quantify registration ambiguity without choosing a camera by looking at the lamp residual, the same two holdouts were rerun while omitting one non-optical body datum at a time. In the 05898 shot all-four-body-mark RMS was 7.8 px in the retained full fit; removing the distant A-pillar produced 14.7 px lens error but worsened total body-marker RMS to 14.8 px, while a wheels/badge-only fit appeared to put the lamp within 5.8 px at the cost of **63.8 px** all-body RMS. These attractive but physically weaker solutions were discarded. Full-fit discrepancy stays recorded at 21.8 px. Full-fit all-four-body RMS in 05938 was 6.5 px. None of these registrations substitutes for manufacturer CAD, measured camera intrinsics or a calibrated scan.
