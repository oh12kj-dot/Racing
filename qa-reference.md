# Actual GT3 / Race Spectator audio QA

The external excerpts below are analysis only; this patch ships no copied recordings.
Original game audio is based on telemetry-controlled synthesis. OEM emitter dimensions, exact
frequencies, directivity functions, volume and true in-car sound pressure were not measured.

| Game family | Reference (source time) | Spectral power by band (%) |
|---|---|---|
| Crest | SRO Mercedes-AMG GT3 Bathurst onboard, https://www.youtube.com/watch?v=ydKLbLyq_0E 00:31–00:43 | 9.7 / 55.6 / 31.6 / 2.9 |
| Flare | 2025 992 Porsche 911 GT3 R Nürburgring pole replay, https://www.youtube.com/watch?v=dY4R0jK1VsY 01:38–01:50; Porsche corroboration https://racing.porsche.com/articles/nuerburgring-article-2-2025 | 3.6 / 33.2 / 51.1 / 12.1 |
| Ridge | Šenkýř Motorsport BMW M4 GT3 (pre-EVO) Brno onboard, https://www.youtube.com/watch?v=5hSpQndszPE 00:39–00:51; team listing https://www.senkyr.cz/en/about-us/videos | 5.4 / 74.8 / 15.1 / 4.7 |
| Mesa | HRT Ford Mustang GT3 trackside 2025, https://www.youtube.com/watch?v=LWnKwrDQotk 03:15–03:27 | 9.0 / 70.3 / 18.0 / 2.7 |
| Ion | SRO Lamborghini Huracán GT3 EVO2 Sugo Race 1, https://www.youtube.com/watch?v=b3jji2vBJX0 early 00:00–00:14, low-load segment, not full-throttle | 15.0 / 63.2 / 18.1 / 3.7 |

Bands 0–160 / 160–800 / 800–2500 / 2500–7600 Hz; analyzed last 12 decoded seconds for each,
taking the trailing section to exclude WebM fast-seek preroll. Relative broadband figures reflect
engine state, microphone/mount, other cars, clip treatment, and level differences in the source.
They are not isolated engine spectra or EQ targets. Examined quantitatively; no subjective
headphone/OS playback or calibrated environmental A/B on the referenced cars is claimed.

Offline DSP verified all five directional curves bounded, all five authored gearbox strikes differ,
dry and stationary/airborne road spray zero, wet rolling onset smooth, stereo rain drop correlation
0.4558, test in check-dsp.py. Use smoke-wet-audio.ps1 against the named release package and
compare-captures.py to quantify the actual paired playback outputs after validation.
