# Original Civic Type R and GR86 models

## Reference decisions

- **Honda Civic Type R FL5, Japanese 2022 launch car, RHD, 6MT**:
  [Honda launch photography](https://global.honda/jp/news/2022/4220721.html),
  [measurements and red-seat interior](https://www.honda.co.jp/factbook/auto/CIVIC_TYPE_R/202209/220901_CIVIC_TYPE_R.pdf)
  (design/interior and packaging/specification pages),
  [Honda photo gallery](https://www.honda.co.jp/CIVICTYPE-R/webcatalog/design/).
  The current gallery includes black-interior photographs; these were used
  for the common dash details only, not substituted for the original red
  launch seats. Factory body dimensions 459.5 × 189.0 × 140.5 cm; wheelbase
  273.5 cm, track 162.5/161.5 cm, 265/30R19 tyres.
- **Toyota GR86 RZ ZN8, Japanese 2021 launch specification, RHD, 6MT**:
  [Toyota launch studio/section gallery](https://global.toyota/jp/album/images/36247773/),
  [launch design and cabin](https://global.toyota/jp/newsroom/toyota/36247773.html),
  [Toyota specification sheet](https://toyota.jp/pages/contents/gr86/001_p_001/4.0/pdf/spec/gr86_spec_202110.pdf).
  Factory body dimensions 426.5 × 177.5 × 131.0 cm (128.0 cm roof without
  antenna); wheelbase 257.5 cm, track 152.0/155.0 cm, stock RZ 215/40R18.
  Factory option body kits and non-stock wheels are excluded.

## Modeled and checked

Civic exterior: separate formed perforated grilles, slim upper bridge,
wrapped multi-projector optics, original bonnet extractor aperture and
louvers, four doors and swept hatch glazing, rear black airfoil on two
supports, and centre three tailpipes with bevelled bores. Civic interior:
original red moulded bucket seats, a split rear bench, right-hand wheel,
independent wheel/arm anchor, high infotainment display, full-width dash
air register, and a live staged-bar tach plus gear display.

GR86 exterior: low distinct coupe volumes, swept single-projector lamps,
wide central patterned intake, side outlets, sculpted quarter windows,
integrated ducktail, split rear apron/dual tailpipes and roof antenna.
GR86 interior: right-hand wheel, detailed red/black trim, real front and
reduced rear seats, manual shift lever and parking brake, cylindrical
dash outlets, and a live circular tach/gear layout.

Both models have new wheels, separate brake calipers (the runtime carrier
must not spin with the tyre), separately mounted mirrors with defined
glazing, thin stop-lamp assemblies, badges omitted, and no factory mesh,
texture or photo assets redistributed. Steering controls share the
standard wheel centre (6, +37, 74) cm and hand contact at
(-5.83, ±16.28, 0) cm in wheel-local space.

Corrected candidate manually compared across corresponding front/rear,
side, detail and cabin views in an independent CPU rasterizer. The Civic
was revised for a slim frontal bridge, tapered hood/fender surfaces and
absolute-position window posts; the GR86 was revised for hood/swept lamp,
roof/antenna and quarter glazing fit. CPU results, including all wheels,
rotors and cabin: Civic 206,670 triangles; GR86 189,520; neither has
non-finite vertices or a triangle with cross norm below 1e-5 cm².
Generated longitudinal/height envelopes: 459.518/140.480 and
426.499/130.974 cm. Measured body breadth excluding mirrors ~189.3 and
175.5 cm; the GR86 shoulder is still slightly narrow. A conservative
body-vertex versus tyre-cylinder test used both sides, 0/±10/±20 degrees
front steer, zero rear steer and -3, 0, +2.5 and +3.5 cm vertical travel.
After arch refinement, the minimum sampled radial separation was
0.43 cm Civic and 0.75 cm GR86; not a continuous triangle sweep result.

Differences remain in the section surfaces, optical internals, seals,
brand/trim labeling, raw cabin dash details and fine material response.
Views are comparable rather than calibrated (different focal lengths,
studio lighting and perspective). CPU verification does not validate
the cooked Unreal materials, motion, wide-angle cameras, or the final
installed package. Both originally authored geometry models are
production-car references, not manufacturer digital twins.

### Native interior and coachwork review

The Shipping passenger/dash and exterior views (families 8 and 9) exposed
overly deep placeholder display blocks, angular facet/door returns, and
heavy longitudinal bend highlights. These were corrected with a thin
Honda-style static launcher layout, period dark Toyota option panel,
continuous matte fascia and cowl joins, inset turbine-style Toyota
registers, climate controls, and one broad side-surface falloff rather
than deep rectangular door recesses. The diagonal frontward stripe in
sunlit exterior views originates at the mirrors; it is a cast shadow,
not a missing side molding. Reference trim and dynamic UI behavior are
not licensed or reproduced. The final CPU pass had 214,632/198,756
triangles, finite samples, and unchanged measured end/roof locations.
The prior wheel-envelope test remained positive (0.43 and 0.75 cm
minimum samples). A new packaged capture remains necessary to judge
native material and shadow behavior after this correction.
