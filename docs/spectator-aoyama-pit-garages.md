# Aoyama garage apron and pit strategy

The pit lane entrance and the garage doors are different places. The old outer
pit wall ran between the pit service area and the garage fronts, and many
garage shutters were shown down. The revised outer barrier passes behind the
garage compound. The boundary separating the main straight from the pit lane,
the existing racing pit line and all team box positions are unchanged.

The pit definition now optionally gives the apron width, which is shared by
rendered surfaces and wheel-ground classification. Roller doors are open on
race day; this is an accessible visual/apron route, not a new autonomous
garage parking behavior. Pit stops still happen at the marked outside boxes.

The garage regression sweeps a GT3 body across five paths at each of the 24
doorways, including the start/finish seam. The old boundary intersected all
120 paths; the new boundary intersects none and remains behind the buildings.
The real pit-entry, service, and track-rejoin fixture is retained. In the
matched 24-car, five-displayed-lap comparison (seed 1812594824), all cars
finished both runs, and the 1 Hz all-car trajectory and race-state history
matched through tick 39,840 (hash bf9c03dee08daa88). Three separate scheduled
pit-stop fixtures went through service and track rejoin without changing
those service timings.

The desktop defaults to five laps, with all cars assigned a StrategyAi.
Planning includes scheduled stops, a rival-triggered undercut and covering a
following rival's stop. The rule window is still 1,500 to 2,100 seconds after
green (25–35 minutes), so a standard five-lap spectator race does not show
strategy stops. Garage access does not change the strategy schedule.
