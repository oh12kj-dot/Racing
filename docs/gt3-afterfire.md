# GT3 exhaust afterfire

This is a spectator-only accent, separate from brake lamps and exhaust haze. It is not a simulation of combustion, ignition tuning, or exhaust pressure.

- Only six of the 24 grid liveries use the afterfire profile (cars 1, 6, 9, 14, 17 and 22).
- The simulation worker reads the actual applied accelerator and actual engine rpm. The cue arms after sustained throttle of at least 74% above 5,400 rpm. An accelerator return to 11% or less within the short lift window may trigger, only above 5,000 rpm, while racing and at 24 m/s or faster.
- It fires on one in three qualifying lifts, staggered by car, with an eight-second per-car cooldown. Brake input isn't part of the decision. No start-grid or idle flashes.
- The burst is eight simulation frames (~133 ms). Its age and strength are recorded, so pause, rewind, and replay use the same cue rather than triggering on rendering history.
- The two-dimensional additive flame shape is anchored to the existing model exhaust outlets, fades with distance, does not add smoke, and never affects handling or collisions. The effect has no sound.
- `sim_race_engine_rpm` is an additive read-only API; previous status, pedal and pose layouts are unchanged. In-tree `tools/ue_python/build_gt3_afterfire.py` is the editor-only material generator. The material is cooked into a separate patch container so original venue and GT3 materials remain unchanged.
- Shipping diagnostics: `-SimAppNoGT3Afterfire` disables rendering independently; scripted `gt3fire:N` seeks to offset N from the first real recorded burst and writes the sampled RPM and accelerator history with `-SimAppGT3Report`. `afterfire_self_test=1` indicates the logic self-test passed.


## Release verification

Built the Windows Shipping target and verified the existing Race Spectator desktop shortcut
now points to the new package. Original content packages and simulation assets were preserved.
All car and wheel poses, status, classification, clock and pedal output remained byte-identical
across 4,800 simulated ticks with identical inputs. The new engine-rpm query stayed finite.
In the fixed-seed replay, car #6 fired at frame 481 (6,799 rpm, accelerator 6.2%, brake 0.1%).
The capture is clear at frame 482, absent before and after, and absent at the same frame with
only the afterfire renderer disabled.
