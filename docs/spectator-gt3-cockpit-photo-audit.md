# GT3 cockpit photo audit

Compare the three official photo references against the latest solar-light build:
[AMG GT3](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3),
[Porsche 911 GT3 R 992](https://racing.porsche.com/cars/911-gt3-r-992), and
[BMW M4 GT3 #46](https://www.bmw-m.com/en/topics/magazine-article-pool/bmw-m4-gt3-rm-sothebys-auction.html).
The BMW photo is a reference for the M4 GT3 family, not documented EVO-only hardware.
Reference and live images differ in camera location, driver presence, and lighting.
Do not infer exact hidden components from these photos.

| Style | Visible in photo | Previous app mismatch | Geometry change |
|---|---|---|---|
| Crest | Meter recessed under a high cowl near the steering column; sloped silver and carbon island with rounded tunnel fairing | Meter silhouetted against glazing; panel seems unsupported | Lowered the meter, blended a curved tapered shade into the fascia, and built slender curved console flanks |
| Flare | Digital cluster embedded in a broad black dash; tall keyed center stack stays separate from the duct and sill electronics | Thin exposed display box shares the same suspended silhouette as the other cars | Lowered cluster and formed its wraparound dark fascia; preserved the distinct panel, duct, and open footwell |
| Ridge | Compact, exposed display mounting, less trim, visible lighter-metal floor features, net/latch | Display mounts visually identical to both others; uniformly dark floor | Moved display into a low backed pod with visible tabs, added pressed floor ribs and fasteners, and anchored the door net at both ends |

The inner dash relief moves only mesh points directly in front of the lowered
display. Geometry audit checked 135 rays from the app's actual passenger eye to
each active screen. The dashboard did not intercept any ray, and the closest
dashboard hit behind the screen in that sample was 4.52/3.94/3.35 cm respectively.
This is a geometric check on the dashboard, not a substitute for the styled
installed render. The existing wheel, hand, paddle, pedal, and replay data
remain untouched. Neither the reference media nor manufacturer logos are
baked into the textures. Recognizable proportions and construction details take
priority over unconfirmed dimensions, exact instrument graphics, wiring or
homologation.
