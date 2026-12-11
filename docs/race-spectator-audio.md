# Race Spectator: audio

The 48 kHz stereo replay mixer follows recorded RPM, throttle, gear, body and
wheel poses, afterfire age, and official start/finish ticks. This does not change
the shared driving physics, actual recorded RPM, or simulation ABI.

## Sound profiles

The cockpit mesh binding identifies the actual chassis. Crest uses a
cross-plane naturally aspirated V8 acoustic proxy; Flare a naturally
aspirated boxer six with a more prominent intake layer; Ridge a turbo
inline-six with a softer exhaust and a separate compressor spool/lift layer.
These are fictional cars and audible analogies, not licensed duplicates.
The pulse arrays model an entire 720-degree cycle independently, with their
own bank delays, pressure variation and resonances. There is no RPM offset
used to fake another cylinder count. The vehicle's actual gear change triggers
a short load cut or downshift transient, not a repeating shift clip.

A camera-side engine follows recorded distance, radial Doppler, pan and
whether the car is approaching or receding. It includes a small stereo return,
rather than perfectly dry, centrally mixed oscillators. In the passenger
camera, exhaust goes through an enclosed path distinct from gear whine,
intake and wind. Trackside and cabin both use short mixed-field CC0 residual
loops as a small gated exhaust layer. Those derivatives retain the rough
content while suppressing narrow moving harmonics; the app controls the
pitch contour and does not loop a whole pass-by. The files have source and
license information in `assets/audio/engine-texture-credits.txt`. Missing
textures fall back to synthesized noise; the PA falls back to its chime.

Kerb/gravel render data is checked against recorded wheel hub heights.
Slip remains an acoustic estimate. Ambient crowd and PA are near the stands;
speech is generated from original Japanese lines using Windows. M toggles
audio. Pause, starvation, and speeds of 4x or higher silence the race.
Seeking clears the sound queue, reflection buffer, and one-shot envelopes.

## Acoustic references

- [Moscow GT Race](https://freesound.org/people/Walking.With.Microphones/sounds/556039/):
  CC0 GT field recording. It supplies a low-volume, filtered residual texture,
  not isolated engine stems. Inspect level variation, spectral edge, crest
  factor and pass-by stereo envelope. The public preview shows peak clipping,
  so do not copy its peak level. Rebuild the derivatives using
  `tools/ue_build/build_race_engine_texture.py` and the decoded 48 kHz preview.
- [Porsche 911 GT3 Cup at a corner](https://freesound.org/people/FritzSounds/sounds/570254/):
  Cup-class comparison for passenger-ear approach versus trackside
  passage dynamics; not included in the app.
- [Road Porsche 911 GT3 onboard](https://newstv.porsche.com/en/article/312184.html):
  recorded cockpit dynamics and gear shifts, not a GT3 R; not included in the app.
  Its microphone/levels are not a universal in-cabin frequency target.
- Engine topology analogues:
  [AMG GT3](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3),
  [Porsche GT3 R](https://racing.porsche.com/en-US/cars/911-gt3-r-992),
  and [BMW M4 GT3 EVO](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html).

The before/after comparison uses replayed trackside and passenger positions,
with a 48 kHz tap on the final Shipping mixer. This verifies audio signal,
timing, and the Windows device path, not physical playback or a blind human
listening test. The original launcher, simulator DLL, maps and packages
are not edited.

## Broadcast distance and downshifts (2026-12-11)

The earlier car mix applied a level curve proportional to inverse-square
amplitude at distance and separately faded it to zero from 105 to 285 m.
Both affected distant optics, even when the long lens kept the car visually
close. The new car gain follows pressure-like amplitude with an 18 m reference
and a soft fade from 220 to 640 m. Direction, stereo pan and Doppler remain;
the air filter is based on range, not on how loud the engine happens to be.
The ambient crowd/PA distance model is unchanged.

A recorded forward gear decrement now raises the synthesized load on the
existing engine for about 0.12–0.15 s. The rev contour follows recorded RPM,
not a generic sample. A short transmission engagement is louder in cabin
than outdoors; it is independent of the exhaust afterfire event. Style-specific
transient lengths and load do not modify driver pedal values, physics, engine
RPM data or the look of the driver. Upshift load cut, pause, mute, seek and
4x behavior are retained.

Capture traces log actual from/to gears and pre/post RPM for audible voices.
The capture-only downshift-off switch is for regression tests, not a user setting.
