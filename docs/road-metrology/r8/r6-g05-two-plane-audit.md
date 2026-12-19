# G05 follow-up: rim and hub are distinct depth planes

This is an alternative-pose sensitivity, not a replacement for the frozen R5/R6 camera. The original eleven-view native comparator still includes the original G05 pose. 2025 ZTK same-car, image 334_V2025082012450812-05938.jpg, 839 × 629 working pixels.

The original G05 hub pick (585,402) is by the brake caliper. Five lug centers give a hub centre near (567,399). The lug hub is recessed; the projection of the outer bead rim center cannot be forced to the lug center. Source reconstruction therefore separates the two depth planes. A seven-parameter camera was fit against sampled visible unoccluded rim arcs, supported by uncertain independent body marks and depth priors, and not against headlamp marks. The aft visible alloy width and road registration are approximate. The optical apex is solely held out.

G05 observed photo-lens-mask IoU (R5 to R6, percent):
- Original frozen registration: 55.66 to 49.93.
- Separate rim and hub planes with badge only: 57.87 to 71.86.
- Separate planes, badge and near cowl mark: 58.28 to 69.89.
- Separate planes, above plus door inlet: 59.02 to 69.42.
- Separate planes with all four non-optic body marks: 59.18 to 64.27.

With the alternative registration the apparent direction of change flips; none of these changes raw in-game images. All four alternative ratios keep R6 recall a little lower than R5, while the narrower R6 geometry has fewer false positives. Depending on the alternate body registration, front rim residual remains 7–8 pixels and some other independent anchors are worse. Therefore do not rank these poses by the optic score or promote their largest value as accuracy. The G02/low physical occlusion and remaining visible outline are separate open checks.

Preliminary shoulder variants are not released. They demonstrate that lowering the return independently from the lens can reveal genuine cover in both low cameras; a full-width 1.25 cm test also reveals falsely projected cover in the original G05 frame. Restricting the return to the outboard flank preserved more of G05 but helped real low measurements less.
