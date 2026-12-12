# Optional light-rain prototype, phase 1

Base: desktop source defb2b78 (RaceSpectator-driving-nose-1212). This branch does not connect rain to scheduled sessions, the default, or the application.

## Audit and design

No current wet preset, rain state in the recording, compound swap, tyre-water interaction, or rain scene exists. By default wheel physics reads `SurfaceKind::properties().grip_multiplier` in TrackGround and free-air planning separately bakes dry stations. Applying only rain graphics, only less wheel grip, or only a vehicle speed cap would misrepresent the change. Current several AI paths consume dry-calibrated handling and stopping envelopes in addition to SpeedProfile; changing one profile is not a full race.

This phase adds a shared explicit SurfaceCondition law. LightRainWithWets is a fixed uniform-light-rain *effective contact* prototype assuming all starters fitted wets; ratios are model assumptions (asphalt .77, kerb .63, grass .68, gravel .94, pit lane .77 of their existing dry grip). This is not a measured wet compound or a slick-on-wet mode. Heights, roughness, rolling resistance, track limits, and dry methods remain unchanged. There is no wet-corner compensation hidden in rendering.

References and limits: Pirelli's [Cinturato WHB release](https://press.pirelli.com/pirelli-presents-a-new-wet-tyre-for-gt-cars/) explains wet tread/compound, cold warm-up, grip under water drainage and transitions; [its Rain tyre documentation](https://www.pirelli.com/tyres/en-gb/motorsport/car/gt/rain) describes drainage and aquaplaning mitigation. [FIA GT World Cup](https://www.fia.com/news/fia-and-pirelli-continue-successful-gt3-collaboration-2025-fia-gt-world-cup-is-go) distinguishes dry P Zero DHG and Cinturato WHB. The references justify different tyre/surface regimes, not numeric friction or lap time at the fictional Aoyama Ring. No puddles, self-drying line, aquaplaning algorithm or crossover strategy in phase 1.

## Evidence

`cargo test -p sim-core --release -j 2 --test wet_track_fixtures -- --nocapture`: 3/3 tests, including an actual wheel-contact probe over a modeled Aoyama kerb. Aoyama straight starting at s300 has zero centerline curvature over the measured stop; five production vehicle spec solvers had effectively zero center drift. Same full-brake commands, 180→7.2 km/h:

| GT3 family | Dry [m] | Prototype wet [m] |
|---|---:|---:|
| Crest | 105.08 | 136.07 |
| Flare | 103.60 | 135.05 |
| Ridge | 105.42 | 135.98 |
| Mesa | 105.99 | 136.12 |
| Ion | 103.71 | 134.58 |

Explicit dry method matches the legacy stopping outputs and compared terminal position/velocity bits for all five. Offline Crest profile is bit-identical dry at 4,139 stations. Prototype wet reduces minimum hairpin speed 15.23→13.60 m/s and passes through 45 m/s at 3233m instead of 3252m. The strongest preservation of speed in sampled straight is 98.13%, compared to 89.28% in the hairpin, not a fixed speed multiplier. These are tests of the contact model and nominal speed profile, not validated completion, wet real-world lap spread, or changed live AI.

## Next independent release gates

1. In a clean isolated full-session arm, initialize weather before spawn and build the ordinary/pit ProfileFamilies and reference line with the same condition; ensure tempo/fuel/compound scaling remains independent (never double-scale for rain). Adapt loaded braking reserve and handling/traction assumptions across overtaking, choosing pit approaches, emergency stopping and rejoin. Wet warm-up can use a separately documented compound fit. Keep same session setup and all dry state/read behavior available, with no new environment-variable default.
2. Compare actual 24-car matched wet runs with dry and "wet contact + dry planner" diagnostic controls. Distinguish early braking, clean finishing, close battles and reasonable incidental slips from repeated avoidable train stalls. Qualify 5-lap zero-stop and 8-lap one mandatory pit, natural active passes, actual solver contacts and progression across several seeds. No deployment from an open-loop stopping fixture.
3. When verified, add optional before-race selection and authoritative weather metadata for every replay frame and camera. Wet asphalt roughness/darkening, rain particles and wheel spray should follow that same state and actual wheel speed/contact, with no stationary spray and no fixed world effects now when seeking. Visibility consequences deserve a separate bounded AI experiment. Keep the non-rain branch dormant and verify 4K frame-tail cost and readable cockpit in primary and off-screen photographs.

## Native default-dry paired parity

`python dry-parity.py <installed RaceSpectator app subfolder> <seed> <laps> <seconds>` (build `dry-default-phase.dll` with `cargo build -p sim-ffi --release -j 2`). Current published DLL SHA 92A4848AC7A82B16D2F2C892FFF2FF58B4539D71F137ED7391B6EB1B34E9603F, candidate 9C673E1209821B46C2259C5BA21AFDC1CED206361EEEB1B8024E8A3441D6A4A9. Identical raw clock/status/body pose/pedals/pass ABI at every matched 5 Hz sample:
- 5-lap seed 1 through 120 simulation seconds: 600 samples, 14,400 car rows, no pit stop yet. Digest 3ca8c6ba64f7d1481cc93d86ef5768c9fb6b377c525d4d78ffe48269a7feb337.
- 8-lap seed 1812594824 through 315 simulation seconds: 1,575 samples, 37,800 car rows, four stops complete. Digest 33f6749baddf10819adbe3edfab473c2aa66c5d2ee9f6c2f7ed8b3e6b06a6385.

These cover a substantial default-dry prefix and first real pit transactions, not full-course closed-loop wet verification. No launcher or shortcut modified.

## Phase 2: experimental field integration (not published)

The optional fixed condition is selected before constructing a session. The base and pit speed profiles use station-specific weather factors, separate from the existing tyre wear / fuel mass axes. Continuous steering, braking, passing and re-entry forecasts use a wet nominal asphalt envelope and a separate measured handling-map cache key. The vehicle solver still gets the original vehicle parameters and wet per-wheel GroundProbe, so the reduction is not counted twice. The same geometrical racing line is used; this does not try to model a rubbered-in wet line, visibility-limited reactions, or tyre-temperature dynamics of a measured wet tyre.

Run `cargo run -p sim-session --release --example wet_field -- SEED LAPS SECONDS dry|wet`. The matching Aoyama race uses the five-body/24-car field, venue walls and production pit policy. Its full-distance metric counts each car passing the starting line once and then completing all requested laps (not simply classified or served the mandatory stop). End time is when all reach that mark, else the stated simulation limit. Controls and finish behavior should not be compared beyond the checker because cars can cool down or be withdrawn.

| Seed / format | Weather | First full lap (leader) | Completed full distance | Classified DNF | Confirmed passes | Stops |
|---|---|---:|---:|---:|---:|---:|
| 1 / 5 | Dry | 90.57 s | 14/24 at 1000 s | 10 | 2 | 0 |
| 1 / 5 | Wet | 101.37 s | 24/24 at 700.8 s | 0 | 4 | 0 |
| 1812594824 / 8 | Dry | 91.02 s | 24/24 at 838.8 s | 0 | 7 | 24 |
| 1812594824 / 8 | Wet | 101.87 s | 24/24 at 863.6 s | 0 | 5 | 24 |

In the wet 8-lap probe, each car pitted once, with 9/7/8 entries in laps 3/4/5. First-lap loss was 10.80-10.85 s, not a real recorded Aoyama lap. The dry 5-lap sample had a cascade of blocked DNFs; the equivalent wet run did not but developed repeated late contacts (2,756 additional sampled car-contact ticks >=1kN between 660 and 700.8 s). The paired 8-lap wet run showed 168 sampled car-contact ticks vs 619 dry across each run; this is exposure to contact, not unique crashes. Causal inspection of the cooldown contacts and multiple holdout seeds are still necessary before this can ship.

The additive FFI export rejects unknown weather and rain on non-GT3, does not change the setup ABI, and verifies old dry and explicit dry take exactly the same path. Exact DLL comparison with deployed default over the first 120 s matched all 14,400 rows and the same digest above. No menu, spray, rain visibility, or launch randomness has been added. Keep dry as the default, with a fixed pre-race chooser; add coherent visual rain before making the option user-visible.

## Desktop optional weather

The desktop start screen offers Clear (default) and Light Rain, with no random selection and no in-race switching. The model uses a nominal GT rain compound with its own cooling and grip-vs-temperature curve and a separate compound ID, not measured tyre coefficients. The pit refits the same rain compound in Light Rain. The generic weather surface model is applied only once. Wet presentation uses cloud cover and darker, lower-roughness paving. Dynamic drying, standing water, aquaplaning, tyre spray and working wipers are not represented.

Release tests: native menu mouse (rain/8 laps), keyboard (rain/5 laps), and default dry (mouse/5 laps), agreed with the first physics frame's 24 tyre IDs. Native toggles preserved the B setting under the Tab master. ABI dry raw test matched 14,400 rows over 120 sec. The new rain compound: 5 laps seed 1 had 24 full-distance finishers, zero stops; 8 laps seed 1812594824 had 24 finishers and 24 valid stops; 8 laps seed 311 had 23 full-distance finishers and one DNF, all 24 made their required stop. First race lap was 100–101 sec in the checked rain fixtures, about 10 sec slower on paired dry seeds. Results are simulator checks, not measured GT3 lap times.
