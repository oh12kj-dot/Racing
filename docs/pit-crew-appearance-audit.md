# Pit crew appearance and clearance audit

## What was reproduced

The shipped Windows desktop build (ae15bafc), dry GT3, seed 1812594824,
pit-service ordinal 1: visible selected workers were zero at -6.15 s
relative to the recorded parking event and three at -5.90 s. At departure
they went from three at +13.30 s to zero at +13.70 s. The former rule
claimed slots using a pit-phase bit and small longitudinal/lateral gates.
There was no walk from or back to the garage. The sampled service poses
did not establish that feet had ever been on the main racing surface.

## Fix

- Find the actual parked bay, then derive the prep and return windows from
  the recorded stop, rather than making each frame's pit phase own the
  existence of its workers. A small look-ahead allows the team to be
  walking from a real garage interior before arrival, and the return
  continues after pit release. Seeking does not advance a separate rig timer.
- Walk physically through the bay opening. Attach the GT3 hand-held tools
  and move the Formula spare/tool props with their staging marks. Do not
  change tire work deadlines, suspension lift curves, booleans for attached
  wheels, physical pits, or how a team selects a pit lap.
- Place the four fixed pit-side marshals by the protected garages. Project
  feet, knees, shoulders/torso and glove/elbow extents against the local
  running-surface border. Reject unsafe poses before rendering.
- Formula staging needs separate door positions for its paired corners.
  Assign ten orderly, independent door positions. Follow the geometric
  walking distance instead of allocating a fixed fraction of the motion
  clock to the indoors and apron segments.

The visual timeline and poses still depend on having the replay frames
published; the crew does not affect the physics or invent a pit event.

## Native acceptance protocol

Use the packaged Windows executable, a fresh user data directory, 8 laps,
a fixed seed and the script pipeline. Enable the constant eye/target
inspection view with `-SimAppFixedPitProbe`. Seek to 0.25 s intervals around
the first visibility at -8 s, pausing at tire-off and tire-on samples, and
again through the return. Use each mode's actual recorded service and at
least one more bay before/after start-finish wrap. Check worker locations,
clearance, expected three GT3/ten Formula crew during work, correct wheel
off masks (GT3 3 then 12 and Formula 15), and no clipping. A rewind to the
same frame should produce identical selected worker pelvis/feet; the
whole-field hash can legitimately change while other pit stops become
available in a still-computing replay.

The first candidate passed dry GT3 (237 snapshots in 3 bays), rain GT3
(237 in 3 bays), and Formula service (189 in 3 bays) for wheel and chassis
clip samples, no main-road worker rejections, and expected wheel masks and
staff counts. The track-border metric saturates at 1000 cm, so that is a
lower bound, not the exact closest distance. The first Formula candidate
still had pairs nearly coincident on their garage approach; the separate
door lanes are specifically for that regression. For final qualification,
re-run the Formula walk check and inspect a fixed-view rendered clip.
A NullRHI pose validation does not verify visual occlusion, camera cuts or
the artistic appearance of the gait.
The second Formula candidate was checked in the exact compiled package:
63 snapshots across the staging and service timeline, three stages/return
included, all 10 workers during service, wheel-off mask 15, no reported
main-road rejections or tyre/chassis clips. Minimum staged separation was
42.0 cm (48.5 cm just after entry), peak 70 people / seven simultaneously
active bays. The selected worker coordinates were identical on repeat.
The scripted fixed camera was configured for the headless pose test; the
offscreen GPU capture did not complete in its time window, so this is
not visual validation of indoor furniture clearances or all camera cuts.
