# Aoyama Ring: reference study and playback verification

The layout and simulation remain Aoyama Ring. Look development draws
from the published Suzuka pit-building side view (section 2.7, photo 15),
the Fuji circuit photography for asphalt and kerbs, and SUGO's forested
racetrack landscape. Reference photography is not included in the game.

- **Suzuka pit and main straight:** the photo shows a regular row of deep
  garage bays below dark hospitality glazing, bright horizontal canopies
  and stepped covered seating. Replace the loosely spaced training sheds
  with structural bays, recessed/open shutters, fans of slab shade,
  metal frames, a continuous gallery, railings and under-roof stand trusses.
  This is a design interpretation, not a reproduction of the Suzuka layout.
- **Fuji pavement:** original mipped paving material layers fine aggregate,
  roughness changes, localized rubber and worn color boundaries. No
  collision surfaces or grip tables are edited.
- **SUGO vegetation:** original variable lobed and needle-tree silhouettes,
  grouped in terrain-dependent forest belts across Aoyama rather than
  constant rows, with soft distance turf transitions.

References: [Suzuka Pit Building](https://www.suzukacircuit.jp/gp-office/pdf/suzuka_circuit_Facilities_Paddock.pdf#page=15),
[Fuji course guide](https://www.fsw.tv/guide/facility/racing.html),
[SUGO international racing course](https://www.sportsland-sugo.co.jp/course/c-racing/).

Comparison must use the same deterministic replay and camera angles.
Evaluate frame-time tail, not just average FPS; separate application stage
cost, engine/game thread, render thread and GPU. An offscreen Windows render
measures frame time but does not measure VSync/compositor presentation.
