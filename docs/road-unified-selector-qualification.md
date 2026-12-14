# ROAD standing-grid handoff: unified path and pace (experimental)

Baseline is production `c4b2e028`. ROAD only, dry standing-grid traffic through the first 1,250 m from each grid slot. Neither engine torque/clutch, tyre parameters, driver assignments, roster, nor line for GT3/Formula is modified. A pure solo does not invoke the new selector and keeps the stock standstill curve.

## Contract

1. Existing decisions (nominal, explicit merge, side clearance, engagement) are proposals, not an exception from screening. The final arbiter measures estimated occupied bodies at matching times before the controller sees the path.
2. The delayed lead is extrapolated from observed velocity/deceleration; the stored pace donor is not evidence it still lies on the selected route. A geometrically verified separate opponent loses longitudinal authority only where evaluated. Unknowns and explicit emergency/conflict authorities still use the stock backstop. If a legacy winning donor is released, check its surviving candidates before choosing another cap.
3. If a tactical crossing conflicts with occupied body space, consider a physically admissible parallel continuation anchored at the observed position and tangent. Do not point into an incompatible alternative just to avoid braking. No rank- or slot-specific concessions.
4. A nominal offset can itself aim outside the painted road. Condition such a route with a smooth edge projection; scoring, pursuit and predicted curvature use the same route, not divergent clamped points. Left/right are treated symmetrically.
5. Compare the follower's possible reaction-and-braking reach against the observed braking lead at the same future time. Turning, an already occupied lateral rear strip, and actual longitudinal threats remain distinct. No global reduced start speed as a fix.

Frozen witness geometries are in `road-standing-grid-occupied-corridor.md` and `tools/diagnostics/road_strip_contract.py`. The live probes are `launch_candidate`, `road_opening_witness` and `road_occupied_race_audit` under sim-session. The latter stops after all results are final, excluding cooldown. The route is calculated from simulated perceived body data, not privileged opponent control state. This is a simplified, uncertain forecast, not proof of continuous future separation.

## Matched native opening results

24 cars, current dry ROAD 5-lap field, Aoyama and venue walls. Results are `contact frames / strong frames >1.2g / peak equivalent contact g / maximum centre beyond body-margined white corridor in m`, first 60 s green. Count is not incident count. Peak g is the simulator's contact-force/mass proxy.

|Seed|Exact stock|U1 (added guard)|U2 (same route/donor)|U3 (survivor fallback)|U4 (paint-qualified proposal)|
|---|---|---|---|---|---|
|3|75 / 7 / 8.57 / 1.818|141 / 50 / 13.71 / 2.946|73 / 2 / 5.12 / 2.571|0 / 0 / 0 / 2.489|30 / 19 / 15.89 / 1.807|
|1812594824|27 / 10 / 11.08 / 1.498|not run|22 / 9 / 8.58 / 1.328|52 / 28 / 15.76 / 15.336|31 / 11 / 12.58 / 1.789|
|42|39 / 16 / 10.13 / 1.772|not run|42 / 1 / 2.32 / 1.320|19 / 1 / 2.74 / 1.508|8 / 2 / 3.26 / 1.723|

Field median lights-out to first 100 km/h, stock→U2: 30.07→25.67, 28.73→23.27, 29.35→24.63 s. Pole is faster only in seed 3 (25.02→22.33 s); other poles remain 24.85 and 24.38 s. No-lead standstill 0→100 unchanged: Mustang 16.73, Z 14.58, Supra 13.40, M2 12.98 and Cayman 12.25 s. Releasing false traffic limits is not fixing the original full-torque-at-idle clutch bug.

- U1 adds an overlapping old pace bound and creates new #11/#13 contact around s214 plus #7/#4 around s899. Held.
- U2 separates physically irrelevant old donors. The old two U1 conflicts did not recur on seed 3. Full seed 3 runs 24/24, 0 DNF/stops/nonfinite, 1 scored pass; 196 contact / 11 strong by tick 36000 vs entire prior stock 166 / 10, peak fell to 5.65g, clear-under-60 longest fell 186→101 ticks. Total at tick 43500 includes cooldown and is not matched. Held.
- U2 edge witness: #11 at s1014–1040 follows nominal active Scenario offset asking t up to 9.2 m, while painted bound is around 5.9 m; no strip override or contact caused the excursion. U3 repeats it. U4 improves the revealed geometry but changes the pack and regresses high-load frames in seeds 3 and 181. Held.
- U3 especially regresses seed 181, first #15→#11 same-strip impact s874 around green+41.8s followed by further contacts/exit.
- U5 changes the owner-matched brake calculation to synchronize time and consider lead braking explicitly; do not infer success from the geometry/unit tests.

### Additional independent gates

|Seed|U5 (synchronized braking)|U6 (physically admissible nearby strip)|
|---|---|---|
|3|104 / 9 / 11.30 / 2.629|22 / 0 / 1.14 / 1.782|
|1812594824|134 / 13 / 7.25 / 0.795|65 / 11 / 8.92 / 1.712|
|42|28 / 3 / 3.02 / 1.797|152 / 33 / 13.79 / 3.558|

The synchronized brake model alone reduced U5 seed 181's peak but produced repeated transverse rubbing near s1018–1058. U6 added lateral alternatives only when both current plan and physically parallel continuation are occupied; it improved the U5 seed 181 contact frames but produced a separate large regression on seed 42. At green+23.033s in that seed both #6 and #8 are reported "Held", so the new candidate is not what steers them into each other. The retained generic lane moves both targets to around t=-6.6 m by 1.25 s ahead. At s235.4 #6 was already pulling sideways into #8 with measured -3.4 m/s just before contact, #8 was simultaneously applying ~0.42 brake. The underlying "held" proposal needs to be physically parallel until a checked merge. U7 changes that exact source geometry, with continuous t/t'/t'' at merge entry, no torque changes. Its separate tests must not be substituted for whole race qualification.

The built U6 native DLL was verified bit-exact against the packaged c4b2e028 DLL across 1200 steps each with states, body poses, controls and race clock on GT3 dry 5, GT3 rain 8 and Formula dry 8. Candidate SHA-256: `C59E20EF9715BF1AD50987C919C1F2B91A288E5138E8694260DF8EF11B2CB880`. Not a distribution artifact.

### Held follow-ups

- U6 seed 181 by tick 31715: 262 contact frames, 34 strong, peak 8.92g. The maximum clear-under-60 duration was 435 ticks. At s≈1560–1672 #21 had safety=infinity and no physically constraining car ahead; its stale EngagementAbort/release_yield used #20 about 6–9m behind and maintained ~54km/h. This revives the earlier rear-donor bug beyond the scope of the opening selector. Tick 31715 was based on raw laps; it is not an official 24-car finish. Commit `3716a7e2` fixes the probe to stop on real checker results including the excluded grid-line crossing and lapped finishers.
- U7 true parallel unmerged path resolves the seed-42 s232 witness, but not general pack behaviour. Seeds 3 / 181 / 42 contacts/strong/peak/outside: 768/93/13.64/2.208; 89/28/8.33/1.548; 162/37/12.62/0.813. Held.
- U8 separately retains nearby bodies' lateral ribbons for merge permission even if they may drift aside, without feeding a pace cap from uncertainty. Seeds 3 / 181 / 42: 225/56/11.00/5.050; 161/36/22.51/2.376; 82/33/8.98/4.026. Held.
- At U7 seed 42 green+41.983s, #4's selected RoadStrip physically moves from t≈−2.4 to +1.2 while slowing ~29→26m/s; delayed #23 goes from 3.6m behind to door-to-door as it also moves. Screening space at constant ego speed while the actual plan brakes is causally inconsistent. Separate branch `impl/road-paced-sweep` goes back to U2, and tests that concrete coupling by re-sweeping the same route under both measured and newly intended braking. It does not inherit the U3–U8 changes.

## Qualification required

All short seeds with no increase in high-load or measurable track egress; matched full races from the same build with fixed start modes and walls. On those: zero new DNFs, no new high-load/clear-road slow or persistent train regression. Verify untouched GT3 dry/rain and Formula across exact off-class FFI bytes. Only then consider measured RPM-dependent torque as a diff of its own and rerun standings, multi-seed safety and standalone launch clocks. Do not mix a simulation candidate with the app's master/desktop until parent integration verifies it.
