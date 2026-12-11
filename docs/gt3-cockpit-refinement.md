# Race Spectator GT3 cockpit refinement

Reference: the official Mercedes-AMG GT3 cockpit gallery and Porsche 911 GT3 R cockpit
photograph. These are design references for the three fictional cars, not replicas.

1. Shape before trim: one continuous cowl and instrument brow, a lower instrument
   mounting, and a sculpted tunnel meeting the dashboard. Keep the telemetry display.
2. Separate the interior visually from the livery: matte dash and roof lining, dark
   door cards with pull straps and fixing points, and clearly distinct cage padding.
3. Add competition details: reinforced seat side/head support, window safety net,
   quick-release-style wheel centre and left/right paddles. Do not change handling.
4. Validate the Shipping candidate, not editor-only geometry: capture the normal I
   camera at race speed on all three bodies, compare to the previous desktop build,
   check steering hand contact, live telemetry, effects and playback. Promote only
   once checked; retain the previous build and shortcut as rollback.

5. Controls: show the current gear and animate pedal/foot links from the
recording. The new additive sim_race_gears export returns the existing gear state in car order. The HUD uses the discrete displayed replay frame; the pedals interpolate the recorded brake and accelerator. None of this feeds back into race physics.

Verified Shipping screenshots for all three body types, side window safety net, continuous dash and buttons, retained afterfire and actual pedal range. Car 1 shows 104 km/h and gear 2 at 7.5 s, and gear 3 in the 10.8s turn, matching the raw state. No playback starvation or non-finite values in the smoke run. 1,500 ticks of prior and candidate race clock, wheel/body poses, standings, pedals and rpm were byte-identical. Previous desktop build left intact.
