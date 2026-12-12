# Recorded pit crew presentation

Use the `SimCarStatus` frames already stored by the Unreal replay. Find the nearest bay by the packaged pit layout. Display crews only after the vehicle is stationary inside the box and current plus interpolated-next status both pass position/speed validation. Never treat a car queueing on the fast lane as a service. Work age is measured from the first frame in that continuous verified station. Looking back, pausing, and playing again use the same clock.

Three restrained roles: one tire mechanic per side, plus a front jack operator. The lane side stays in a nose staging spot when the geometry leaves no safe working width. A short visual unmount substitutes a separate animated tire only around a visible mechanic; the simulated wheel state, stop duration, seals, assistant and race outcome are unchanged. The jack handle moves with the mechanic's hands; body height is not synthetically changed. Gear and people leave before the nominal service hold closes. When a neighboring vehicle enters the apron, people and tools clear from the action. Track marshals and pit-wall engineers retain their existing appearance.

## Validation entry points

Run the ordinary eight-lap format to obtain actual stops. Script mode only:

    pause;pitseek:1,-.3;pitcrewstate:pre1;shot:pre1;pitseek:1,6.67;pitcrewstate:work1;shot:work1;pitseek:1,12.25;pitcrewstate:rear1;shot:rear1;pitseek:1,20.4;pitcrewstate:clear1;shot:clear1;pitseek:1,6.67;pitcrewstate:repeat1;pitseek:2,6.67;pitcrewstate:work2;shot:work2;pitseek:2,20.4;pitcrewstate:clear2;quit

`pitseek:N,s` waits for the Nth distinct bay to record a fully qualifying station stop and moves to a consistent crew-side camera, with an offset in recorded seconds. Add `-SimAppPitCrewReport=...` for per-step and final reports. Check work vs repeat pose hash (same), pre/clear active crew zero if no other services are active, and distinct bay in visible evidence. `min_lane_margin_cm` is the observed minimum reserved body/foot margin from the fast lane; it is not proof of a physics collider for crew. Geometry supports no road collisions or new driving behavior.

Reference photography: [BMW M Team WRT at Misano](https://www.press.bmwgroup.com/deutschland/photo/detail/P90611491/misano-ita-18-20-july-2025-gt-world-challenge-europe-powered-by-aws-sro-sprint-cup-gtwc-team-wrt-46-bmw-m4-gt3-evo-valentino-rossi-raffaele-marciello) and [Valencia](https://www.press.bmwgroup.com/deutschland/photo/detail/P90522136/valencia-esp-14th-to-17th-september-2023-bmw-m-motorsport-fanatec-gt-world-challenge-europe-powered-by-aws-sprint-cup-bmw-m-team-wrt-46-bmw-m4-gt3-valentino-rossi-ita-maxime-martin-bel). The fictional uniforms and wheel action are visually adapted, not imported from these photographs or treated as scanned geometry.
