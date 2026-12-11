# Five-family GT3 field

- New fictional families: **Mesa**, inspired by the Ford Mustang GT3 EVO, and **Ion**, inspired by the Lamborghini Huracán GT3 EVO2. Neither is licensed or a scan. Reference pictures were used for proportions and distinguishing cues; the rendered brands and liveries remain fictional.
- Mesa uses a front-engine naturally aspirated V8 proxy, low-wide honeycomb intake, three-segment rear lights and swept fastback. Ion uses a mid-engine naturally aspirated V10 proxy, wedge nose, narrow light signatures, centre roof intake and a raised rear bulkhead. Cockpit profiles are adaptations of the existing procedural cockpit, not literal replica interiors. Audio is synthesised rather than copied from recordings.
- Same-event regulatory reference: [IMSA Laguna Seca bulletin, page 3](https://www.imsa.com/wp-content/uploads/sites/32/2026/04/23/TB-IWSC-26-34-Laguna-Seca-Event-BoP-04232026.pdf#page=3). Mesa uses 1315 kg / 8250 rpm and Ion uses 1342 kg / 8300 rpm in the configuration. This is an event-specific mass (fuel and driver excluded in the source) and rpm cap, not a universal specification. Wheelbase dimensions, longitudinal weight distribution, individual torque samples, ratios, body dimensions and aerodynamic coefficients are model estimates, except where matched to a published value. Reference pages: [Ford](https://www.ford.com/performance/mustang-gt3/) and [Lamborghini](https://www.lamborghini.com/en-en/motorsport/motorsport-models/huracan-gt3-evo2).
- New field setup code: preset APP / mixed=3, repeating style order Crest, Flare, Ridge, Mesa, Ion, Ridge. The older APP / mixed=2 stays available for exact three-family tests. Fixed seed 1812594824 rebuilt baseline CSV matched the existing three-family control byte-for-byte; the five-family FFI field completed 24/24 first timed laps.
- Renderer startup selects the roster based on the loaded world. Shipping does not honor a command-line map override by default, so set the packaged `GameDefaultMap` to `/Game/Spike/Maps/L_Expanded`; cook both maps. The classic test runner explicitly keeps mixed=2 and never needs the new map.
- Vehicle build: use `tools/blender/generate.py --variant mesa|ion`; for cooked presentation use the profile with x dimensions normalized to a 2.75 m wheelbase, because the renderer applies actual wheelbase scaling at runtime. Use the measured profile in the physics assets. Run the editor roster importer against an existing current L_Spike and package that same project without rerunning baseline scene generation. Do not rebuild the core control gate against a changing car roster.

## Verified Windows release

The existing Race Spectator desktop shortcut now launches
`dist/RaceSpectator-five-gt3-20261212-r3/RaceSpectator.exe` with its unchanged
`-SimAppVenueWalls` argument. A launch with no positional map argument
loaded the expanded roster. All 24 cars (including all four per new family)
completed the fixed five-lap smoke. The first-lap legacy control matched
byte-for-byte; none of the experimental corner-AI policies was promoted.
The package retained the latest cloud/sky build's other containers and
settings, and QHD/4K borderless presets were verified. The old shortcut
and executable were saved for rollback.
