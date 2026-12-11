# Race Spectator: GT3 exterior and cockpit refinement

## Plan and reference

The goal is to recognize each model in a normal broadcast/chase view and again
from the passenger camera, without changing the physics, audio, livery or camera
controls. These are fictional cars based on production GT3 photo references,
not replicas or scans. No manufacturer textures, logos, or CAD were imported.

| Model | Exterior priorities | Cockpit priorities | Primary references |
| --- | --- | --- | --- |
| Crest | Tall grille with closely spaced vertical vanes, wide centre opening and separate outer ducts | Open-top racing wheel, compact driver binnacle, a long centre console with guarded switches | [Mercedes-AMG GT3 EVO gallery](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3) |
| Flare | Oval headlamp pods with four light units each, front arch louvres, low grille and continuous rear light signature | Wider display, low colour-coded touch panel, passenger-footwell power enclosure, squared wheel | [Porsche 2026 911 GT3 R](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html), [Porsche 992 cockpit specifications](https://newsroom.porsche.com/en_US/2022/motorsport/porsche-911-gt3-r-generation-992-customer-racing-car-premiere-29222.html) |
| Ridge | Twin tall grille openings with horizontal slats, separate front light accents and slim segmented tail lamps | Squared wheel with separate switch clusters, higher square-button console and compact display | [BMW M4 GT3 EVO](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html), [BMW M4 GT3 No. 46 cockpit gallery](https://www.bmw-m.com/en/topics/magazine-article-pool/bmw-m4-gt3-rm-sothebys-auction.html) |

## Implementation and acceptance

- Work on high-recognition features first, then check the result in the real game
  camera. Do not redraw the three body shells from scratch or change their axle
  pivots; the production proportions and decals remain approximations.
- The Blender generator uses one grille outline for the body pressing, rim and
  pattern, and follows body surface samples to place vents. UE updates only
  the selected body/trim/lamp meshes for the 24 cars in the shipping map.
  Per-instance overrides and material-slot names remain attached to the same
  parts. The original wheel components, exhaust mounts, seats and cockpit
  anchors stay in place.
- The cockpit meshes branch by model while reusing replay-driven steering hand
  poses, shift paddles, speed/RPM/gear display, and pedal motion. The added
  console controls are visual, not interactive.
- Test all 24 slots and all three close front, rear and passenger views in
  Shipping using the same seed. Confirm one full race with dynamic brake lights,
  afterfire, HUD finish, and no non-finite or playback-starved frames. Promote
  through the existing desktop shortcut only after render and race verification.
