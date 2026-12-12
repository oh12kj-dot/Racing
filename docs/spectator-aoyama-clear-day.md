# Aoyama clear-day presentation

The two full-lap ribbons used the median left and right wheel tracks from the
GT3 telemetry. But long, even strips read as rails. The median wheel paths now
only locate an irregular, low-contrast wear field inside the asphalt material.
The material receives metres from the field centre and a continuous
bend/deposit estimate. Wear is wider and darker around braking and bends, fades
on straights, and breaks up with the existing aggregate textures. There is no
overlay mesh or additional material draw. Neither the path nor the wear field
is an input to the simulation.

The weather pass reduces cloud cover/density and aerosol haze, retains direct
sunlight, and uses the same settings for scene generation and existing maps.
Run `tools/ue_python/refresh_aoyama_weather.py` on the working content project
with `RACE_WEATHER_REPORT` set. Run `tools/ue_python/build_aoyama_surfaces.py`
to rebuild the road shader, then rebuild and cook Win64 Shipping. If using
separate build staging, build/cook from the latest integrated asset project
instead of recreating the scene and discarding vehicle/track content.

For QA, compare the same scene, seed, camera and replay time. Use
`-SimAppNoRubberLine` to check the effect of just the wear field against the
otherwise identical asphalt. Check a road-level bend, the starting straight
and a high overview so a route-like graphic is not reintroduced.
