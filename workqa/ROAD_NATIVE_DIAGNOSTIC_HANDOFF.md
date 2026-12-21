# Native ROAD branch measurement (QA only, never enable for packaged build)

Clean lock base: 307764ad84fbbb3e1355c6bc2e985b831a0ab193. Default features
do not enable road-native-diag. Rust hooks are cfg-gated at compile time and
never write path, pedal, traction, interaction or RNG state. Feature-on
diagnostic fields only copy measured values. The files are local/isolated;
no commit, packaged build, shortcut, checkout used by the user, or remote
was modified.

Light syntax/mocked safety checks (no Rust/app execution):
    powershell -NoProfile -File workqa/test-road-native-eye-safety.ps1 -VerifyLiveAssets

Check the host without reserving it or running the native harness:
    powershell -NoProfile -File workqa/run-road-native-eye.ps1 -CheckOnly

Only after the racing coordinator allocates a quiet lane:
    powershell -NoProfile -File workqa/run-road-native-eye.ps1 -ApproveNativeWork

The runner will not execute until explicitly armed. It declines per child if
CIM reports UE/editor/packager/ShaderCompileWorker, Race Spectator playing or
rendering, another native-eye executable, Blender, Rust/Cargo, MSVC/CL,
UBA/linker or other named build tools, including actual UAT/UBT DLLs in dotnet
arguments. An inaccessible dotnet command line fails closed. It requires
6 GiB free physical RAM, 8 GiB free commit, and two NVIDIA samples above
3 GiB free VRAM and at or below 20% GPU load (equality allowed at each bound).
Unknown inventory/counters/GPU also means defer. This protects entry into each
process, not exclusive control over future unrelated app launches. Art/weather
keep priority; the guard does not stop external jobs. The small GPU sensor can
terminate only its own hung probe. The runner has one local mutex, an isolated
build target and one BelowNormal compile job.

Capture starts only with exact isolated HEAD and a matching package marker;
it copies four read-at-runtime JSONs, checks all 13 compile-embedded vehicle
specs against actual package files and records SHA256 of all 17. The run directory
is unique. Both variants reuse only that snapshot, not live dist; expected hashes
are verified before/after runs. No inherited RACING_* option is accepted.
A different desktop deploy before copying requires reattestation of data/source,
not changing the expected hash to make it pass. The light test also performed
one real read-only copy of those 17 inputs, all exactly matching the locked
checkout and current package. No Cargo/native app was launched: active external
playback and UAT/UBT/CL made it inappropriate. Compile and the equal-fingerprint
test are still pending.

The existing native.csv hard_v/hard_car headings describe interaction.v_safe
(as supplied by Driver::safe_bound), not the separate final-stage cap or
whether it is applied. ROAD_ROUTE_EPOCH_PLAN.md documents the terminology,
exact capture gaps and a proposed opt-in measurement without runtime changes.

Default-source verification: python workqa/assert_default_source.py produced
byte-exact (after Windows CRLF normalisation) equality to HEAD on all four
changed Rust files after stripping the 14 cfg items. Cargo's existing default
feature sets are untouched. The main sample parsed with rustfmt; this is syntax
and source structure evidence, not a compiler or native run. The guarded runner
will compare files of exact floating-point word fingerprints for all sampled
all-car pose, wheel force/angle, pedal, target, safe-cap, and engagement states
with diagnostics off and on for both replays, plus actor counts and identity.
Same hash only verifies those instrumented native fields and cases, not all
arbitrary state in the game.

Output columns (see road_native_eye.rs headers):
- native.csv: world and perception ticks independently ordered; driver reaction
  and raw/noisy snapshot ages and completeness; perceived ego pose and actual
  vehicle pose; requested and applied gear/pedals; native selected smoothed
  target, clamped aim, controller-used tracking target when tracker is active
  (legacy pursuit uses the clamped aim), and nominal curvature at the update
  point; native winning braking-sweep station and curvature, permissible
  speed/decel/distance when it actually binds; hard bound, rival and reasons.
  Read-only per-spec PerformanceEnvelope separately models residual tyre brake
  and drive at current speed and nominal path; not measured contact forces.
- eyes.csv: all 23 actors for each complete raw delayed snapshot and for the
  same driver-observed noisy view, with sample tick, t, wrapped world s,
  relative station, rates, yaw, dimensions, and withdrawn status. Raw peer
  relative station uses the same perceived ego reference as noisy solely for
  aligned comparison. Filter only by case tag/tick, never by scene geography
  or speed. Incomplete views are explicit in the native.csv row.
- axles.csv: last 240Hz physics step of each 60Hz driver observation:
  actual steer angles, per-wheel available normal friction and use, axle
  load/Fx/Fy, gear/rpm, actuator torque including gear/clutch/engine braking,
  requested service brake and exact wheel-substep average opposing torque
  (combined friction-limited wheel braking plus rolling; not a service
  brake-only measurement). Native controller observation/actual last wheel
  step have different temporal boundaries and must not be conflated.
- bits: one deterministic little-endian all-car exact numeric fingerprint per
  simulation tick, saved separately for default and diagnostic examples.

Witness selectors are read-only sample boundaries, not policy: the five
meaningful exposures are R5/42 #6 abort and #14 complete, R5/66231 #13 lap2
abort and first-lap #9/#13 complete. An additional small later #13 ROI records
loss of hold/queue, not a sixth training/control episode. Road RNG, traffic
coverage and input paths are unchanged because nothing is steered/replayed by
the observer. Use the validated exact native snapshot data for independent
actuator and no-go tube verification before even proposing a runtime change.

