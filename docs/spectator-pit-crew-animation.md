# Recorded pit crew presentation

Use the `SimCarStatus` frames already stored by the Unreal replay. Find the nearest bay by the packaged pit layout. Display ready workers behind the working line as the assigned car approaches (within 32 m) or leaves. Move into the bay only after the vehicle is stationary inside the box and current plus interpolated-next status both pass position/speed validation. Never treat a car queueing on the fast lane as a service. Work age is measured from the first frame in that continuous verified station. Looking back, pausing, and playing again use the same clock.

Three roles, at recording speed: one wheel mechanic on each side, plus the
air-jack operator. Both mechanics replace their front tyres, move together
to the rear, then clear the bay. The air-jack operator holds the hose
connection while the car is raised and checks the release at the end.
Three visual wheel states are **fitted**, **removed** and **being seated**:
during a swap only the affected simulated wheel meshes are hidden; two
separate visual tyre props depict removing the old tyre and seating the
replacement. This never feeds back into wheel or traffic physics.

| Time after validated stop | Visual stage |
|---|---|
| 0.18–2.05 s | Crew enters only after the car stops; lane-side entry around the nose |
| 1.52–1.97 s | Air coupling and rise to 9 cm body / 5 cm hubs |
| 2.18–3.24 s | Front left and right off, replacement wheels seated |
| 3.38–4.39 s | Both mechanics move to the rear |
| 5.25–6.40 s | Rear left and right off, replacement wheels seated |
| 7.01–7.53 s | Car back on the ground |
| 7.48–9.02 s | Check and signal; crew withdraws behind the working line |

The lane-side boot trajectory is biased along the car rather than into
the live lane. Wheel props leave the axle before rolling away from the
hub; the tyre may use a 60 cm edge strip only when both recorded frames
have no nearby traffic in that buffer. The GT3 crew has a separate
37 cm apron allowance measured from the painted edge. Nearby passing
cars are tested against the actual pose using inflated, oriented body
envelopes at both recording endpoints, not just a binary proximity flag.
The reported lane margin is relative to that permitted apron, **not**
always the paint. A positive margin does not mean no boot ever reached
the stripe. If a
car is parked too close to the road or a vehicle intrudes into the
working area, do not assert that the obstructed wheel has been removed.
The logged projected foot and knee margins use conservative cylinders;
they do not prove the absence of every mesh intersection.

## Native validation

Use the ordinary eight-lap format (seed 1812594824), and an isolated
Shipping executable with the identical packaged DLL and content. Script
mode only, one capture per tagged command:

    pause;key:Tab;pitseek:1,-.64;wait:.26;pitcrewstate:arrival;shot:arrival;pitseek:1,2.53;wait:.26;pitcrewstate:front;shot:front;pitseek:1,2.95;wait:.26;pitcrewstate:front_new;shot:front_new;pitseek:1,5.69;wait:.26;pitcrewstate:rear;shot:rear;pitseek:1,6.03;wait:.26;pitcrewstate:rear_new;shot:rear_new;pitseek:1,7.83;wait:.26;pitcrewstate:signal;shot:signal;pitseek:1,8.92;wait:.26;pitcrewstate:clear;shot:clear;pitseek:1,2.53;wait:.26;pitcrewstate:front_repeat;shot:front_repeat;pitseek:2,2.53;wait:.26;pitcrewstate:other_front;shot:other_front;pitseek:2,5.69;wait:.26;pitcrewstate:other_rear;shot:other_rear;quit

`pitseek:N,s` waits for the Nth distinct bay to record a qualifying stop.
With `-SimAppPitCrewReport=<folder>/crew.txt` and
`-SimAppRaceReport=<folder>/race.txt`, run
`python tools/ue_build/check_gt3_four_wheel_pit.py <folder>`. Front and
rear off-masks must be 3 and 12, while arrival, signal and clear use mask
0 with the car on the ground. Check both lateral sides of the screenshots;
the service camera is raised to see the crew across the roof. The
reference images describe GT3 work posture and tools, not exact elapsed
times or an SRO regulation for this fictional format.

Reference photography: [BMW M Team WRT at Misano](https://www.press.bmwgroup.com/deutschland/photo/detail/P90611491/misano-ita-18-20-july-2025-gt-world-challenge-europe-powered-by-aws-sro-sprint-cup-gtwc-team-wrt-46-bmw-m4-gt3-evo-valentino-rossi-raffaele-marciello) and [Valencia](https://www.press.bmwgroup.com/deutschland/photo/detail/P90522136/valencia-esp-14th-to-17th-september-2023-bmw-m-motorsport-fanatec-gt-world-challenge-europe-powered-by-aws-sprint-cup-bmw-m-team-wrt-46-bmw-m4-gt3-valentino-rossi-ita-maxime-martin-bel). The fictional uniforms and wheel action are visually adapted, not imported from these photographs or treated as scanned geometry.


For the recorded driver, Formula, service gait, body clearances and
reproducible pose tests, see [athlete motion](spectator-athlete-motion.md).
