# BMW M2 G87 and Porsche 718 Cayman GTS 4.0 visual audit

Review of the ROAD SPORT package at `ae15bafc`. Scope: original geometry referenced
to photographed 2025 M2 and 982 Cayman GTS 4.0 production road cars, not a mesh
extracted from another game or a licensed model. The five viewpoints below
cannot reveal hidden components or verify every option combination. Track
lighting, race numbers and driver equipment are intentional game differences.

## Evidence

- BMW direct manufacturer photography: [front P90553540](https://content.presspage.com/uploads/3243/20af2cc2-18d1-42f8-b893-c67674426f3e/800_P90553540_highRes_the-new-bmw-m2-06-20.jpg?10000),
  [side P90553552](https://content.presspage.com/uploads/3243/57a67188-ff2d-41b2-a917-059dd7c35c65/800_P90553552_highRes_the-new-bmw-m2-06-20.jpg?10000),
  [rear P90553550](https://content.presspage.com/uploads/3243/30128dc2-6af7-481c-8c66-a0b54b5573b9/800_P90553550_highRes_the-new-bmw-m2-06-20.jpg?10000),
  [interior P90553306](https://content.presspage.com/uploads/3243/bfc76b90-b3c3-4a39-95ce-531ea25b3c3b/800_P90553306_highRes_the-new-bmw-m2-06-20.jpg?10000),
  and [the dimensional drawing, p. 3](https://www.press.bmwgroup.com/asia/article/attachment/T0443241EN/618424).
- [Porsche Newsroom](https://newsroom.porsche.com/en_US/model-range/718/718-cayman-gts-4-0.html):
  GT Silver Static 055 / 4E9A2801 front three-quarter, 057 / 4E9A2825
  side, 049 / 4E9A0191 rear three-quarter; Interior 081 / 4E9A3779. Use
  the details gallery as context for the lamp, wheel and intake construction.
- Native baseline: near-square front / rear, side, front / rear three-quarter
  and passenger frames for each car; local CPU captures from consistent
  viewpoints for each correction. Register side photos by their wheel centres;
  allow perspective, suspension load, trims and editorial exposure to differ.
  No manufacturer photo is included in the game.

## Differences found, prioritised by visibility

| View/system | M2 gaps in shipped geometry | Cayman gaps in shipped geometry | Disposition |
| --- | --- | --- | --- |
| Side profile | Windscreen foot too close to front axle, long glass footprint, overly upright bumper ends | Windscreen too far forward, side window tapers to an oversharp point, not enough upper-quarter paint, rear bumper too vertical | Move measured landmarks; shorten the rear glass and roll bumper ends inward. Axles and nominal roof heights stay put. |
| Front | Outer returns too straight; undercut at lower contour missing; simplified kidney blade ends, headlamp optics and marker | Nose seen side-on too blunt; lower wing corners too square; simplified side-channel separator, headlamp optics, LED position | Rework common surface to turn inward smoothly; mesh depth/louvres retained. No promise of exact reflector or lens prescription. |
| Side surface | Door and shoulder transitions lack the precise pressed radii; mirror folding seam and window guide simplified | Rear shoulder/intake intersection, sill taper and small door crease differ from GT Silver photo; mirror shape and side indicator too simple | Retain existing independently shaped doors and open side ducts; painted quarter/bumper outline now differs by model. Exact panel radii and trim clips need measured surfaces. |
| Rear | Tail-to-quarter joint too flat, bumper/undertray reads as a straight plane, optical housing lacks internal structure | Bumper corner and exhaust area too square; flat taillights lack reflector separations, blade cap not an exact GTS match | Round/deepen lower shell and add rear optical separators behind the independently driven guide. Registration, diffuser and tailpipe geometry remain game approximations. |
| Glazing / roof | Broad clear area, little mask or installation detail; no apparent roof liner and wipers | Broad rear hatch can look like a continuous pane; no roof liner or wipers | Reduce sheet outline geometrically, apply opaque headliner and physical wipers. Shared glazing transmission/paint response is separate; no OEM printing or heated-glass bus. |
| Wheel / tyre | Correct nominal stagger; shared radial tread approximates actual tyre; manufacturer wheel recess, lugs and caliper geometry not reproduced | Split spokes approximated, brakes and compound-specific markings differ | Preserve axle centres and factory nominal dimensions. Fit validation below; hub-fixed calipers need a nonrotating wheel attachment, not triangles baked to the spinning tyre. |
| Front cabin | Sparse glovebox and dash surface, generic pedals, seat texture, controls and display content; driver gloving only approximated | Flat passenger panel, sparse console and dark vents, simplified seat/carpets, missing switch detailing | Add the detailed glovebox and switch stack for Cayman, physical foot controls, seat inserts/seams, headlining and wipers for both; retain live gear and steering. Navigation fixtures are fictional. |
| Hidden parts / materials | Boot/engine bay, moulded housings, fasteners, seat belts, reflectance and leather grain not OEM | Front boot, rear engine and bulkhead package, acoustic/grain construction and finish not OEM | Nonvisible bays are not opened; final materials and surface/texture accuracy need measured or licensed references. |

## Two correction passes

1. Correct the envelope first. The windshield foot at the side is approximately
   0.29 wheelbase behind the M2 front axle and 0.18 behind the Cayman front axle
   in the aligned manufacturer side photographs (manual pixel picks, roughly
   +/-0.025 wheelbase). Mesh comparison uses the centre plane landmark, not
   an exact perspective match. M2 moved from (137.35 - 74.0) / 274.7 = 0.231 to
   (137.35 - 58.0) / 274.7 = 0.289. Cayman from (123.75 - 86.0) / 247.5 = 0.153
   to (123.75 - 80.0) / 247.5 = 0.177. Roof crowns and rear glass edges were
   moved separately. The bumper sweep uses a depth bound so adjacent sections
   remain ordered longitudinally even at the tucked rear corners.
2. Audit the same viewpoints after the first pass. Add built-up optical
   separators without moving the brake layer, fitted wipers and cabin surfaces.
   Check tyre fit and cabin clearance without increasing the whole body scale.
   Validate the final translation unit with the project's Unreal 5.8 Shipping
   compile settings, and export CPU body, wheels, head, steering and switches.
   Native captures of the new body are a separate release gate; CPU images do
   not validate game materials, frame rate or mirror/lighting behaviour.

### Fit and final checks

- Use the actual tyre shoulder profile, not a square-cylinder proxy.
  Opaque-body triangle vertices, edge midpoints and centroids sampled at
  each side's production track centres, in 1-degree steering steps through
  +/-29 degrees in front (rear straight), at hub-height offsets -4.5, -3,
  0, +3 and +4.5 cm. This exposed intrusion into the 718's front liner at
  full steering and into both wheel tubs under compression (worst initial
  front M2 -1.95 cm, Cayman -1.66 cm). Raising only the arch crown and
  tapering the inner return removed the sampled contacts. Minimum signed
  distance proxy: M2 front/rear 0.50/1.00 cm, Cayman 1.14/0.82 cm.
  This is not a guarantee beyond these sampling parameters.
- Check the roof underside against an analytic envelope of each helmet
  shell, chin guard, visor and pivots using nominal -3-degree pitch and
  -15-to-+15-degree yaw, and both normal head height and +2 cm raised.
  Minimum vertical margin to the new headliner: M2 17.02 cm, Cayman
  3.24 cm. At head height the side glass slopes outward below the
  eave; horizontal distance to the side pane remains positive.
- Final CPU geometry (including wheels, steering, occupant and readout):
  134,548 M2 and 142,074 Cayman triangles. No non-finite coordinates,
  zero shading normals or degenerate float32 triangles. Static observed
  lengths/roof heights stayed at 458.25/140.30 cm and 440.61/127.56 cm.
