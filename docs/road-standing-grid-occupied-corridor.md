# Dry ROAD: held corridors during a standing-grid handoff

The prototype is isolated from the desktop release. ROAD only, dry only for the new corridor policy. Existing GT3 and Formula traffic, pit, recovery, and standing/rolling rules are not switched. No ranking or equalisation is used.

## Reproduction, before changing the handoff

Start from 1474d031 with only the measured first-clutch torque sample (a11baa39). The telemetry program was added separately at d25bf356. Run:

```text
cargo run --release -p sim-session --example road_opening_witness -- 3
cargo run --release -p sim-session --example launch_candidate -- grid road 3
cargo run --release -p sim-session --example launch_candidate -- straight road_mustang
```

Same dry Aoyama P24 Road Sport field, full wall asset and road tires. Green-relative ticks are used by the two examples. At ticks ~1960–2090 cars #2 and #4 follow coincident HeldStart paths at t=-7.74m (reference t~-5.7m), with #4 closing on #2. #6 approaches on a distinct SideClearance path that bends into this strip. At tick 2081 #4/#6 touch, with 5.42/5.85g force/mass proxy, followed by #2/#4 at tick 2090 (7.51g). #6 is yielding to **#3** in the old opening logic, not to the interacting #4. Deleting the old yield target doesn't prove that any pair has room.

## Principle

Paint defines the road on which a two-column holding lane is created, with allowance for body width. Continue the **currently selected** held lane or the exact prospective merge if that merge can actually start. Evaluate it against the fresh delayed view of neighbours' observed longitudinal speed/deceleration and lateral motion, with projected bodies. A merge observes both front and rear occupants, keeps the established adjacent-car gate and uses the same quintic candidate that gets committed. Brake only for an ahead car whose occupied footprint can intersect the selected route in a physically relevant closing/braking envelope; not merely because it is expected to return to the reference line. Existing ordinary lead, avoidance, tyre-authority, caution and stale-view checks still run. This is a conservative predictor, not access to rivals' actual future steering.

## Candidate acceptance

- The pure geometry test checks a parallel separated car, an actually cutting car, a braking same-strip car, the same scene with a genuinely converging ego route, an approaching rear vehicle during merge, and a fast lead that should not constrain pace. The paint-envelope geometry test checks both sides across the finish wrap.
- Keep the direct engine/launch reference no-traffic test for all five Road Sport families; do not use 0–100 through congested track bends as a standalone mechanical metric.
- Witness both the original clock window and actual track stations 868–887m; traffic timing changes with a safe route, so checking only the old clock is insufficient.
- Compare the representative seed 3, 1812594824 and 42 against unchanged ROAD. Full: 24/24, five laps, zero nonfinite/retirements/unscheduled pits, no increase in severe contact or long clear-strip 60km/h queues. Also check invariant off-class state over matched native GT3/Formula. A better first 60s is insufficient to release.

## Current measurements (candidate 93b8c330)

- All six targeted geometry/rejoin tests passed. Trace confirms both earlier collision pairs and all three cars cross the actual original stations 868–887m with no contact, not just at the old timestamps.
- First 60 s traction/handoff: stock→candidate contact frames (seed 3/1812594824/42) 75/27/39 → 15/0/0; 5/0/0 high-load frames in candidate, no DNF. Pole 0–20 = 4.83/4.70/4.58 s, 0–50 = 7.80/7.67/7.55, 0–100 = 21.67/21.58/21.38 (stock 25.02/24.85/24.38 to 100). Centre outside white 1.818/1.498/1.772 m → 1.785/1.845/1.901 m.
- Straight solo numbers match the tested measured-torque-only change for all five: 0–100 Mustang11.95 (stock16.73), Z10.62 (14.58), Supra10.08 (13.40), M2 9.68 (12.98), Cayman9.60 (12.25). Do not describe this as matching real-car times.
- Native non-ROAD parity over 1200 ticks, all 24 cars, byte-identical pose/status/pedals/clock vs desktop-source 1474d031 in GT3 dry5, GT3 rain8 and Formula dry8. Native DLL SHA256 11A573B029BEFAB7C381DBB3C6C6EE070B0CF9FD59D98ECF294ABEE8D20FC812.
- **Whole-race release gate failed.** Seed3 24/24, no DNF/pit/nonfinite, passes same 1 and contact frames 166→120. But strong contact frames 10→19, peak8.57→8.76g, clear-under-60 604→2765 car-ticks, longest186→284 ticks, slow-train317→1445. Most candidate contact frames appear only after tick30k. Not safe to publish, and no desktop/source target changed by this experiment.

## Causal sequence after the first proof

|Trial|Measured effect|Why held|
|---|---|---|
|V14 / 93b8c330|First minute contacts 75/27/39→15/0/0 across three seeds. Full seed3 120 contacts vs166 and all 24 finish.|19 vs10 severe frames and 2765 vs604 aggregate clear-under-60 car-ticks.|
|V15 / da56773a|Straight held strip removes an artificial kink for #7 at station 959m: actual geometric curvature ~0.027→0.0068/m, 59.7→109.95km/h.|First minute 214 contacts, 104 strong, 12.38g, 9.02m maximum centre outside paint. #10 cuts its nominal reference across the still-held #11.|
|V16 / 989bb7a9|Maintains checking while the actual held lane still exists and detects a faster car that crosses before its tail is clear. Original #10/#11 contact no longer occurs.|Different #10/#13 contact, first minute 260/42/11.24g. The reference creates this crossing even without an explicit pending merge.|
|V17 / 446b8776|Local C2 recapture keeps #10 in clear parallel space (t≈−4.5 at s974). First minute 164/18; runoff 0.077m.|Peak rises to13.84g from recapture still rotating toward #21, 13.84g solver force/mass at tick2633.|
|V18 / 8a1a02a2|Offers a tyre/geometry-checked absolute lateral stop for an endangered recapture.|The candidate is not admitted in the critical replay; all first-minute observations unchanged.|
|V19 / 0d5d385f|Requires physically feasible full lateral stop at admission; removes the 13.84g #18/#21 hit. First-minute peak 8.20g, 0–100 pole16.65s.|161 total contact frames and 28 strong vs stock75/7. Different #12/#13 hit. Not released.|

Contact categories here are solver frame counts and force divided by simulated mass times gravity, not human acceleration. Source 1474d031 never received any of these changes. Its equivalent seed181 5-lap reference (measured separately) is 24/24, 238/21/11.08g, 1036 eligible low-speed car-ticks, longest135, slow-train729.

### Frozen witnesses and next architecture

- V11 #4/#6 at s869–874 and #2/#4 at s878–883: two held lanes on the same painted-side edge compress; the third is selecting a side escape. One of its start-yield selectors references #3 rather than the eventual physical contact.
- V14 #7 around s957: the start of the slow train is a real authored held-lane kink with free air and no safety bound. Most later slow entries by tick6000 are following/avoidance responses. It is not the old stale engagement-donor failure.
- V15 #10/#11 at s981–985: #11's held strip has outlived the old fixed release distance. #10 is ahead and faster, yet is only 2.5m ahead centre-to-centre in the delayed sample and sweeps laterally at about 4.4m/s. It cannot be treated as past just because it is pulling away.
- V17 #18/#21 at s988: #18 has already committed a recapture but keeps turning into #21 while the ordinary longitudinal solver is reacting to real traffic. The held car cannot be expected to yield into a different conflict.
- V19 #12/#13 at s981–984: #12 is following the nominal reference (no explicit lateral owner) and crosses into #13's existing held strip. Its longitudinal authority already commands substantial braking. Checking only explicit lane changes cannot detect this category.

Run the local replay contract with `python tools/diagnostics/road_strip_contract.py`; it uses measured local poses to check projected oriented-body intersection, including ahead-and-faster lateral cuts, an active transition, a nominal Scenario crossing, genuine braking demand when no route is available, and a harmless parallel car. These tests are a physically grounded fixture, **not** a working new planner or proof of race-wide improvement.

The next appropriate scope is to treat Scenario, hold, overtaking, recapture and merge as equal candidates in *one* local route/pace feasibility calculation. Preserve the existing occupier's strip until bodies clear; examine both candidate trajectories at common reaction-time samples; if no lane is physically feasible, retain the standard physically limited braking target. Validate successive ownership handoffs and the full 24-car race; do not keep patching whichever car happened to hit next or compensate by slowing the class.
