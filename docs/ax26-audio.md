# AX-26 trackside audio

AX-26 is fictional. Its sound is synthesized, not an F1 recording. The
[2026 Formula 1 power-unit guide](https://www.formula1.com/en/latest/article/2026-regulations-explained-all-you-need-to-know-about-the-new-power-units.14jfv7a36905uDJDdNyfQd)
and [Honda RA626H presentation](https://global.honda/jp/POWEREDbyHONDA/2026_ra626h/)
provide architecture/character references only. No source audio ships with the game
and the staged reference is not a calibrated trackside measurement.

- A two-revolution V6 model uses five interpolated bands at 3,200, 5,450, 7,700,
  9,950 and 12,200 RPM. Previously the last timbre table was at 7,300 RPM.
  RPM, load and Doppler still drive the voice. The high table tapers harmonics
  that could alias near the audio Nyquist frequency in a close pass.
- Paired grid entries share one of five fictional timbre profiles, with small
  differences in intake and exhaust response and in shift cues. This does not
  reroll pitch, change gearing, or simulate a specific engine manufacturer.
- Six nearby direct voices retain their direction and speed. Farther cars feed a
  quiet stereo bed weighted by residual engine energy. Speed-linked road and
  aero noise is strongest side-on; engine directivity leaves an exhaust tail.
  The GT3 bank and mix, race simulation, radio, and commentary are unchanged.

## Replay check

Capture stereo PCM from the old and new Windows Shipping builds using
`-SimAppVenueWalls -NullRHI -nosound -SimAppFormula -SimAppSeed=1812594824 -SimAppLaps=5 -SimAppSeconds=30 -SimAppPreroll=3 -SimAppNoSurround51 -SimAppAudioCapture=<wav>`
and `-SimAppScript="key:K;waitplay:24;quit"` (fresh profile; this turns commentary off).
For the GT3 control, remove `-SimAppFormula`. The native test is not a hardware
speaker test. Compare timestamps/track positions rather than bit-identical PCM:
the audio block and camera update schedule depends on the render loop.

Same 24-second Formula replay: 48 matching half-second timestamps (at most
0.02 m difference in distance to the closest car); 35 samples contained multiple
high-RPM profiles, with up to six direct high-RPM voices. Upshifts and downshifts
were present; no clipped PCM or skipped playback frames were reported.
The GT3 control kept its profile allocation and 30 upshifts / 3 downshifts; its
8–18 s segment RMS differed by 0.06 dB and had no clipped PCM. Both Formula
and GT3 clips use the same seed and camera path across old/new builds.

