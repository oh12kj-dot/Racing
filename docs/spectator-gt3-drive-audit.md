# Race Spectator: GT3 driving-behavior audit (2026-12-11)

## Method

- Read the DLL and SimAssets from the installed desktop release, without altering the shortcut. Venue surfaces and walls enabled, APP/GT3 preset, 24 cars, mixed three GT3 families, normal start logic. One-lap repeats with seeds 1, 2, 3, 4, 8, 11, 22 and 1812594824. Telemetry sampled every 3 simulation ticks (20 Hz).
- White-line excursions count **the car's center** on the outside for at least six consecutive samples, from green+15 s through the first timed lap. These are episode starts, not unique cars or sporting penalties. The course table must be interpolated at its explicit stations; the baked frames have nonuniform spacing. Deep means more than 0.5 m outside. A contact proxy is overlap of two oriented footprint rectangles in the horizontal plane; same-pair overlaps separated by 2 s or less are merged. It is not a physics impact signal. Heading-loss proxy: absolute heading error >0.55 rad, speed >8 m/s for five samples.
- Pass numbers are completed passes reported by the simulation API, not differences between two leaderboard snapshots or a comparison to a real GT3 race.
- Development build data also includes selected line, steering and driver decision. It is not assumed to be bit-equivalent to the installed binary. Experimental paired comparisons run one build with identical seeds, assets, options and different trial selectors; the installed binary measurements serve as the independent baseline.
- Trial gates: better excursion counts (including deep events) without trading them for appreciably more contact proxies, heading losses, uncompleted laps or loss of completed passes; a slower field alone is not a remedy. Inspect task-wide and per-seed stats, and note that one lap is not a full season test.

## Reproduced on the installed desktop binary

- 192/192 timed finishes across the eight 24-car races. Six completed passes total (three races had zero).
- 106 sustained white-line excursions, 54 deep episodes. Recurrent positions include 1.03 km (higher speed), 3.31–3.34 km (low-speed hairpin) and 3.47–3.48 km (exit). Multiple cars produce separate events. Exit crossing is not just a start/finish wrap or camera effect. Example, seed 1, car 12 at about 88.55 s, center over the positive-side white line at s≈3476 m, about 142 km/h.
- Source diagnostic, 9769 guarded straight samples (no alternate path, free-air mode, 45 m/s+, near-flat path and lead >60 m): 90% of samples were within 7.3 cm of the line. The residual lateral acceleration proxy was 0.49 m/s² p90 and 1.17 m/s² p99; its tail clusters around sector transitions (about 1.31 and 1.41 km). No evidence here of a broad oscillation on steady, clear straights. This does not rule out pack oscillations or rendering hiccups.
- Avoid treating all excursions as excess entry speed. High-speed runs extend past the same lateral target region, but low-speed cases around the hairpin also overlap with car-to-car contact and recovery. A black-box trace alone does not establish a single underlying cause for every excursion.

## Candidate comparison

- **Route**: smooth inward shift of the suggested line in the two highest-priority sectors; no change to track limits, physical tyre grip, or collision.
- **Reserve**: plan at 94% of nominal available grip (speed planning only). Do not confuse this with changing the physical tyre. Retain the same attack and safety checks.
- **Narrow**: test a small smooth correction only to the positive-side line peaks near 1.04 and 3.47 km. Keep low-speed hairpin and recovery as-is for this candidate.
- Changes exist only in a separate test workspace. Do not copy new DLLs into the installed app without a defensible behavior and regression check.

Local reproducibility: diagnostic data, runnable FFI probe, isolated trial source and analysis scripts are in the audit build directory. The underlying C API is the same one the Windows worker calls. The source-only line diagnostic is available as `cargo run --release -p sim-session --example gt3_drive_audit -- <seed> <laps> <out.csv>`.


### Paired results: six seeds, 144 entries per arm

| Variant | White-line episodes | >0.5 m out | Contact proxy | Heading loss | Completed passes | Timed finishes | Median of seed lap medians |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rebuilt unmodified control | 80 | 45 | 54 | 14 | 6 | 143 | 100.30 s |
| Route (wide sectors) | 56 | 17 | 45 | 1 | 8 | 143 | 99.95 s |
| Reserve (more conservative speed planning) | 84 | 50 | 42 | 6 | 2 | 144 | 100.52 s |
| Narrow (two small outward apex corrections) | 51 | 34 | 33 | 4 | 5 | 143 | 98.16 s |

Preselected comparison bands (1.0, 3.33, 3.47, 3.64 km) had, in that order:
control **8/13/21/9**, route **0/3/21/15**, reserve **8/18/17/11**,
narrow **0/9/7/5**. A repeat of seed 1 with the separate narrow-test binary
with trial disabled matched the original rebuilt control's CSV SHA-256.
The published DLL and rebuilt baseline diverge later in some seeds; do not
use the published counts as the denominator for this controlled table.

**Decision:** Reject the general speed reduction. The wide route shows improvement
in severe events and preserves passing but shifts white-line breaches toward the
final 3.64 km sector (9 → 15). The narrow route reduces white-line and contact
proxies at all four preselected bands in aggregate but has more outside those
bands by one, one fewer pass, and still one uncompleted lap, and is not a fix
for all low-speed hairpin cases. It is the better next prototype for targeted
correction; neither route is accepted for a desktop release from these trials.

Source traces show distinct patterns: around 1.03 km, the reproduced episodes
were from avoidance mode (13/13) with the car about 1.85 m outside the reference
line at onset. Around 3.47 km, 19/24 episodes were in FreeAir and the median
error relative to the reference line was 3.13 m. In the exact installed DLL's
four extra body-pose traces, all 17 episodes in the 3.29–3.37 km band began
below 60 km/h; only two were preceded within six seconds by the same car's
rectangular overlap with another car. Contact cannot explain all of these events.

For overtaking, two independent 350-second source runs (seeds 1 and 1812594824)
made 46 attack entries, 20 alongside entries, and 15 completed passes combined.
The two largest per-tick refusal buckets were outside the tow (94,607) and
insufficient closing advantage (74,975); window refusal 4,647 and geometrical
side checks 22. These are controller evaluations, not distinct opportunities.
Do not simply loosen the braking safety rule. First log and normalize unique
car-pair opportunities, then test speed-difference-aware approach and overlap
timing while checking contacts and exits at the same time.

Additional installed-FFI run: seed 1, five-lap configuration, nine completed passes. Car #2 stopped off course around s=424 m in the fourth track crossing interval; below 0.5 m/s from 311.15 s, retired at 340.95 s. The not-running flag was correctly latched; this does not demonstrate a stuck retirement flag. No candidate five-lap acceptance is claimed.
