# Garage access and shared pit surface

The prior shot at pit crew boxes 05 onward showed a continuous low wall across the door fronts, between the marked stop area and buildings. Pole-to-pole this was the authored PIT OUTER boundary, not the separate divider against the main race course. Many individual shutters were also closed.

The authored wall now fans behind the garage compounds and returns to the existing pit perimeter after it. The original main straight divider is untouched. Venue collision and exported frame wall data use the same authored source, and the exported new perimeter matches across every junction. All shutters are raised; the pit bay pavement reaches the door threshold and a short bevel joins the garage pad. Garage interiors are visual, not AI driving destinations.

Verification:
- 120 sampled crossing paths (five per garage, through the lap seam) intersected the old front wall; none intersects the new perimeter. Outer wall is >3.1m from even the most outboard auxiliary building position, approximately.
- Rust BodySweep runs the same 120 portal tests, with 2.3m half length and 1.0m half width. Packaged render and native collision seam/elevation agreement tests also pass.
- The optional garage_front_t extends the rendered apron and physical paved wheel-surface classification; pit driving centre, stop-box class/coordinates and lane bounds are unchanged. All 24 garage rows tested.
- Three scheduled test stops service/release and rejoin with the same ticks as before, zero samples outside drivable wheel limits and zero recoveries.
- Windows Shipping screenshots from the shared pitcrew view (before and after), new garage-low and garage-overview. New native DLL hash 7F645882E778BD128533E3468D20527610F97A420915C717CEAC83604B527566.
