# GT3 instruments and dashboard trim

The instrument pod displays replay speed in km/h, a twelve-segment tachometer, accelerator (THR)
and brake (BRK) levels. Nothing is inferred from the camera or game clock: the values are read
from the same recorded speed, engine rpm and applied pedal positions that drive the vehicle
effects. Pausing and seeking show the values for that point in the replay. The LEDs top out at
8,000 rpm as a visual scale, not a change to the engine limiter.

Visually the pod has a bevelled housing, upper visor, mounting stays and fasteners. The centre
console now has a low bevelled base, individual push buttons and toggle switches, a guarded
red switch and fixing screws. The passenger-side vents have a shaped surround. Select a car
and press I for the usual cockpit view.

The generator `tools/ue_python/build_gt3_instruments.py` defines the dedicated cooked
screen material. `-SimAppGT3CockpitReport=<path>` includes the screen count and peak telemetry.
In scripted QA only, `venueview:gt3dashN` looks directly at car N's instrument cluster.
No vehicle physics, replay or simulation DLL change is required.


## Release verification

Verified 24 active displays and seven shipping captures. The visible speed of car 1 matched
the read-only simulation samples at rest (0 km/h), under throttle (104 km/h) and in the
corner (144 km/h). The braking capture lit the brake bars and only a portion of the throttle bars.
The other two body types were captured, and the existing I camera and afterfire remained usable.
The shortcut was switched only after verifying the release manifest and retained file hashes.
