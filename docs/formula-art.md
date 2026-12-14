# AX-26: open-wheel visual pass

This is a fictional car, not a W17 reconstruction. No sponsor markings,
photos, models or textures are imported. The same wheel geometry is used
on both sides, with different front and rear sizes and outboard faces.

## References and priorities

1. [Mercedes, British GP](https://www.mercedesamgf1.com/news/in-pictures-the-best-images-from-silverstone-2026):
   [M611988](https://images.ctfassets.net/1fvlg6xqnm65/6P3YzgAXCwd9GlosVytO62/c848a68143bbfdbe9a95c6978a0056af/M611988.jpg)
   shows the depth of the front wing, tapered outer fence and separate
   swept footplate. Compare the [launch views](https://www.mercedesamgf1.com/news/mercedes-amg-f1-2026-challenger-w17-revealed)
   for the spoon shape. Replace the single wedge at each end and separate
   the flap leading edges. Keep the wheelbase and suspension poses intact.
2. [M611895](https://images.ctfassets.net/1fvlg6xqnm65/1bDGNiRySi2HnmVXf8jDD9/1dc371b60c3f80b8cba6714a96021e0d/M611895.jpg)
   and [M613295](https://images.ctfassets.net/1fvlg6xqnm65/4jp7Ygb8vBP3XLVFwF5se2/93c4d1003aba62b4236f5b84b703fdbe/M613295.jpg):
   shallow black plates cannot convey the upper intake or the swept pod
   edge. Use an open lip, returning walls and a recessed bulkhead. Split
   the upper intake. Give the halo a flared junction, the helmet a single
   shell with a wrapped visor, and each mirror a two-point support.
3. [W17 on track](https://www.mercedesamgf1.com/car/2026), including
   [rear three-quarter](https://images.ctfassets.net/1fvlg6xqnm65/37RkMYDyiaINawxj6ERovv/84fe31514293e2bb57afd7fc92922989/W17_On_Track_Desktop_Wallpaper_2.jpg),
   and [FIA British GP submissions, page 15](https://api.fia.com/system/files/decision-document/2026_british_grand_prix_-_car_presentation_submissions.pdf#page=15):
   use these for relative rear proportions only. Narrow the wing, shape
   the endplates and open the exhaust. Recess the outboard rim, split
   spokes and centre hardware inside the sidewall. AX26 is an original
   stencil on the rotating slick, not a real compound code.
4. [Mercedes steering wheel](https://www.mercedesamgf1.com/news/how-does-an-f1-steering-wheel-work):
   [cockpit](https://images.ctfassets.net/1fvlg6xqnm65/74PcTXPsCC91EOjtc3RscZ/a9bc58bcbba2f0bb209f630183631a8b/M360743.JPG)
   and [controls](https://images.ctfassets.net/1fvlg6xqnm65/aQO6aBZV5lPCqvdXxWnaL/b52dd93cddd5ac0d285ba1064c4885b5/M360749.jpg)
   are older references, not proof of the W17 wheel layout. Use layered
   glass, switch bezels, indexed selectors and textile grips. The live
   display uses the recorded gear and the existing 13-step RPM band.
   Switch bodies and selectors are decorative, not new driver controls.

## Reproduce the comparison

Use the same Shipping pack and SIM DLL as 74ee1ddf, rebuilding only the
game executable with the changed FormulaGrid.cpp. Record the original
and candidate with seed 1812594824 and no changes to the lens or exposure.
Pass `-SimAppVenueWalls -SimAppFormula -SimAppSeed=1812594824 -SimAppPreroll=1`
and a distinct `-SimAppOut` for each capture. Pause and seek to zero.
For each tag, run `venueview:<tag>;wait:.35;shot:<tag>;wait:.12`.

| Tag | Body-local camera (cm) | Focal length (mm) |
|---|---|---:|
| formulafront | 840, -485, 154 | 34 |
| formulaside | 25, 754, 110 | 25 |
| formularear | -660, -570, 160 | 32 |
| formulapod | 299, 355, 155 | 38 |
| formulaeye | 4, 4.1, 69.5 | 15.4 |

Repeat at 13.283 seconds to inspect hand, gear and shift lights under
steering lock. Check 24 cars, no non-finite values or playback starvation,
and the F-key start path. The reference photos are not a calibrated match
for these cameras. The wheel face, visor reflections, tyre surface, floor
and diffuser remain approximations. This pass adds no active aerodynamics,
new controls, physics changes, race rules or materials to cook.
