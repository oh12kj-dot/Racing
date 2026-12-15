# Driver and pit crew motion

The Unreal renderer reconstructs an original articulated cast from recorded
race frames. No motion-capture data, likeness, third-party mesh or reference
picture is in the package. These are visual cues, not a second simulation:
they cannot schedule a stop, change a gear, change the field or release a car.
All distances in the rig are centimetres.

## Reference observations

- The [Mercedes cockpit](https://www.mercedesamgf1.com/news/how-does-an-f1-steering-wheel-work)
  and [driver workload](https://www.mercedesamgf1.com/news/explained-driver-workload-during-a-lap)
  show the close steering grip and the position of controls behind the rim.
  A fingertip can pull a paddle without the palm leaving the spoke. In a
  [manual cockpit](https://mag.toyota.co.uk/2022-toyota-gr-supra-manual-reviews/)
  or [right-hand-drive GR86](https://toyotagazooracing.com/jp/insidegr/vol71/)
  the console fixes which hand can release and which must continue steering.
- The [Formula 1 pit-stop photographs](https://www.formula1.com/en/latest/article/anatomy-of-a-pit-stop-how-do-f1-teams-service-their-cars-in-less-than-two.5p9LNdd8XJdvP4mRsXoGsB)
  and [Mercedes team breakdown](https://www.mercedesamgf1.com/news/insight-chasing-pit-stop-perfection)
  show low, spread stances, prepared replacement tyres, hands on the upper
  tread and jack operators working from the ends of the car. The fictional
  AX-26 keeps ten workers: a pair at each corner and two jack operators.
  Real crews can use three workers per corner, stabilisers, adjusters and
  backups. Neither their staffing nor a record stop time is simulated.
- [Porsche at Sebring](https://newsroom.porsche.com/en/christophorus/porsche-911-gt3r-black-magic-sebring-12083.html),
  [Porsche DTM](https://newsroom.porsche.com/en/ppdb/2025/06/porsche-911-gt3-r-driver-ayhancan-gueven-triumphs-in-thrilling-rain-race.html)
  and [Manthey LMGT3 at Fuji](https://www.manthey-racing.com/early-championship-win-and-defence-lmgt3-one-two-lead-six-hours-fuji-manthey)
  illustrate the different roofline, service posture and tyre-handling reach
  for closed cars. Rules differ. The in-game sequence remains one mechanic
  per side visiting two axles, a separate coupler operator and a controller.

Reference photos are qualitative. This is not a timecode match to a race
video or a claim of human equivalence.

## Presentation

- ROAD and AX-26 no longer scale a single arm to span shoulder-to-wheel.
  Fixed upper arm and forearm lengths bend around an elbow pole; a small
  shoulder adjustment handles reach limits without slipping the grip.
  GT3 uses the same reach solver with its inclined column, seat envelopes,
  pedal inputs and recorded mirror checks. The three classes use historical
  acceleration for restrained head motion and a short gaze window.
- In ROAD the Z, Mustang, M2, 718, Civic and GR86 have the inboard hand
  move from the rim to the lever; the other hand stays on the rim. The
  rendered Supra, R8 and GT-R use paddles, as do AX-26 and GT3. Only
  recorded forward-gear transitions trigger a gesture. No lever or clutch
  motion was recorded, so the manual reach begins at confirmation, not
  before the shift. Its eased stroke is an approximation, not an H-gate
  trace. Gear and clutch simulation remain untouched.
- A distance-based gait alternates planted and swinging feet. Toe roll,
  knee bend, weight transfer, shoulder counter-rotation, worksite crouch and
  grasp cues derive from the same route and job age, including withdrawal.
  At a corner or a constrained apron the guard can shorten the step. Ground
  lock is exact on the straight kernel at constant effort, not guaranteed on
  all blended poses. Ghosting through a blocked car is never a reason to
  force the rig visible.
- Formula jack and tyre operators stage separately. The car-to-box anchor
  handoff blends before withdrawal. GT3 mechanics keep the old and new tyre
  to opposite sides of their reach and follow them between axle jobs.
  A moving neighbouring car is no longer a reason by itself to relocate a
  worker by metres. The local check uses both recorded positions and the
  actual oriented shell envelope; tyre staging still uses the conservative
  exclusion strip. See [GT3 timing and tests](spectator-pit-crew-animation.md).

## Verification

Compile the two C++ tests below independently with C++20, assertions on.
The first checks restraint, gaze and pulse timing. The second uses the
actual reach, step and shift functions with sampled cockpit anchors. Its
GT3 fixtures include the five wheel-to-hip offsets in the Shipping report
and the extrema of fore, lateral and vertical harness travel.

    tools/diagnostics/crew_motion_test.cpp
    tools/diagnostics/athlete_kinematics_test.cpp

Use an isolated Shipping stage with the same sim DLL and content. The
native pit script uses the packaged bootstrap, scripted cameras, venue
walls and recorded eight-lap mode. Pick a fresh output folder for each run.
In PowerShell:

    $probe = 'tools/ue_build/probe_pit_release_crew.ps1'
    & $probe -Package $stage -Output $ax -Render -Formula -Seed 3 -Bays 1 -Seconds 425 -AgeList '-3.8,-1.7,-.5,-.08,.03,.23,.45,.73,1.1,1.25,1.65,1.89,2.12,2.35,2.57,2.9,2.95,3.02,3.1,3.19,3.3,3.41,3.5,3.6,3.72,3.85,3.95,4.1,4.25,4.4,4.55,4.7,4.85,5,5.15,5.3,5.45,5.6,5.75,5.9,6.05,6.2,6.35,6.5,6.65,6.8,6.95,7.1,7.25,7.4,7.55,7.7,7.86,8.5'
    python tools/ue_build/check_pit_release_crew.py $ax --formula --anatomy
    & $probe -Package $stage -Output $gt -Render -Seed 3 -Bays 1 -Seconds 485 -AgeList '-3.8,-1.7,-.5,-.08,.03,.23,.73,1.22,1.68,2.14,2.55,2.86,2.92,3.01,3.1,3.21,3.39,3.45,3.92,4.4,5.21,5.53,5.86,6.34,7.15,7.72,8.62,8.9,9,9.12,9.24,9.36,9.48,9.6,9.72,9.84,9.96,10.08,10.2,10.32,10.44,10.56,10.68,10.8,10.92,11.04,11.16,11.28,11.4,11.52,11.64,11.76,11.88,12,12.12,12.24,12.36,12.48,12.6,12.72,12.84,12.96,13.08,13.2,13.32,13.44,13.56,13.68,13.8,13.92,14.04,14.16,14.28,14.4'
    python tools/ue_build/check_pit_release_crew.py $gt --anatomy

The motion-only switch does not require one clip to contain both an
extended traffic hold and a genuine green release. It still rejects a
premature green, unsafe withdrawal, reported body contacts, a length
error >= 0.5 cm or a sampled pelvis speed >= 6.5 m/s. Omit it to test a
multi-bay sequence containing both events. The collision telemetry covers
conservative body, wheel and lane volumes, not all mesh triangles, fingers
or soft fabric. Inspect the native frames as well as the reports.
