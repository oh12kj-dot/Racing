# Overtaking v3, step 1: BoP specs and the closing gap (Opus, 2026-11-19)

Asked by the user ("Specs + closing gap"). Step 0 is `overtaking-v3-step0.md`.

**State: the BoP specs are made, and the field was run with them. The closing-gap change was not made: the evidence shows the gap law is not what keeps cars apart.** No default race changes: every addition is opt-in.

## 1. BoP specs (data only)

`tools/make_bop_specs.py` writes three specs from `gt_proto_a`. Only the torque curve, `cd`, `cl` and mass differ, so sim-vehicle is unchanged. The torque balances each spec's planned lap against A. The probe is `phase5_variants::probe_spec_stretch_times`, which takes `SPEC_FILES`.

| spec | torque x | cd x | cl x | mass | planned lap vs A |
|---|---|---|---|---|---|
| `gt_bop_straight` | 0.9959 | 0.88 | 0.90 | 1245 kg | -0.001 s |
| `gt_bop_corner` | 0.9939 | 1.10 | 1.12 | 1245 kg | -0.000 s |
| `gt_bop_light` | 0.9598 | 1.00 | 1.00 | 1195 kg | +0.002 s |

- **Planned time, Straight against Corner:**
  - main straight (s 273-958): -0.24 s, about 16 m;
  - first corner complex (s 1-273): Corner +0.14 s back;
  - other straights: 0.08-0.14 s each;
  - each corner: 0.04-0.09 s.
- **Wiring:**
  - `variants::{bop_params, bop_field_params, BOP_COUNT}`;
  - `World::attach_field_racing_lines`;
  - the test runner's `PB2_BOP=1`, which makes a mixed field the BoP set (car `i` is A, Straight, Corner, Light by `i mod 4`).
- Without the switch nothing changes.
- **Unsourced:** real GT3 top-speed spreads; the search found no speed-trap data. The spread here comes from the step 0 estimate of what a pass on the main straight needs.

## 2. The BoP field in races 7-12 (both arms, 12 races) against the same seeds on the old field

Measured with `tools/overtaking_step1.py`. The baseline is target/pb2-accept-pq3.

| | old field (12) | BoP field (12) |
|---|---|---|
| position swaps off the pit road | 24 (2.0 per race) | 35 (2.9 per race) |
| line gap, same lap, car ahead | median 1.27-1.30 s, under 0.5 s 0.6-0.8% | median 1.27-1.28 s, under 0.5 s 0.8% |
| criteria failing | none | criterion 2 in 3 races (3 rear-end contacts), criterion 4 in 1 |

The BoP shape barely changes how close cars run.
- **On the main straight a Straight car behind a Corner car is only 0.46 m/s faster** (gap log, below).
- **Its gains are given back where it brakes.**
- **The 3 rear-ends are new incidents.** They were not diagnosed; this is an exploration, not an acceptance.

## 3. Why followers do not close (read-only diagnosis, prints in the runner, all opt-in)

The prints:
- `PB2_GAPLOG=1`: each car in Pressure every 30 ticks, with its gap, speeds and limiters. It also gives free-air control rows.
- `PB2_PAIR=a,b,t0,t1`: two cars, their free target's parts, grip and tyres.
- `PB2_NOWAKE=1`: the aero wake off.
- `PB2_ABIL=1`: prints the abilities and stops.

**3.1 The gap law hardly ever binds.**
- In Pressure (races 1 all and 7 all), `v_G < v_free` on 1% of samples.
- The planner's binding target is `v_free` on 98% of samples, and its lowest part is usually `v_pace`.
- Followers run 0.15-0.35 m/s further below their free target than free-air cars do. Free-air cars run 1.4-1.6 m/s below it themselves, because that is how the target compares with the actual speed.
- **So shortening the gap law (the planned "closing gap") would change nothing.**

**3.2 The dirty air is not the cause.** With the wake off (race 1 all), every car's median lap is within 0.1 s of the baseline. Car 17: 91.65 s against 91.72 s.

**3.3 Driver pace does not reach race pace on worn tyres.**
- The 24 drivers' abilities are random (pace 0.4-0.9), not sorted by grid slot. So faster drivers do start behind slower ones.
- **Best laps follow pace** (correlation -0.48, spread 2.0 s). They come right after a stop, on fresh tyres.
- **Median laps rise with grid slot** (90.55-92.05 s), so the field runs as trains.
- **Case:** car 17 has pace 0.77, braking 0.85 and cornering 0.85, and a best lap of 88.85 s. Car 19 has pace 0.67, braking 0.50 and cornering 0.49, best 89.72 s. After its stop, car 17 is on tyres 4 laps fresher than car 19's, yet it sits 1.0-1.2 s behind car 19 for 15 laps. Lap for lap the two are within a few tenths.
- **Pair trace (ticks 150 000-166 000, by 200 m stretch):**
  - car 17's pace target is 0.3-0.9 m/s above car 19's everywhere;
  - their actual speeds match within ±0.5 m/s;
  - both run about 4.5 m/s below the cap (8-14% in corners) and 2-3 m/s below their own pace target.
  - Car 17 is in FreeAir mode 91% of the time (Following 8%).
- **Reading:**
  - on the straights both are at full throttle in the same car;
  - in the corners and braking zones something common to both cars holds them well below the drivers' targets, so the drivers' 0.8% pace difference never appears.
  - On fresh tyres it does appear, which suggests the common limit is the worn tyres' real grip below what the plan assumes.
  - **Not yet shown which limiter it is.**

**3.4 The discriminating check (pair trace with grip, `PB2_PAIR`, ticks 150 000-166 000).**
- **The grip hypothesis is falsified.** Each driver's grip belief `g_plan` matches the tyres' real grip, or sits slightly below it: car 17 0.94 against 0.95 real, car 19 0.945 against 0.948. The plan is not optimistic.
- **Per corner (three passes each):**

| corner | car 17 apex | car 19 apex | planned apex (`v_horizon`, both) | first brake (17 / 19) |
|---|---|---|---|---|
| T 1400 | 29.92 m/s | 29.39 | 34.8 | s 1416 / 1421 |
| T 1800 | 28.99 | 28.32 | 31.3 | s 1754 / 1786 |
| hairpin | 13.76 | 13.73 | 15.2 | s 3187 / 3189 |

  - Both cars reach the apex 2-5 m/s (about 7-14%) below their own planned apex speed.
  - Car 17 brakes no later than car 19, and once 32 m earlier, although its braking skill is 0.85 against 0.50.
- **The same holds in free air.** Slowest 20 m stretch, free-air cars against the pair:
  - T 1400: 29.69 against 29.98 m/s;
  - T 1800: 27.22 against 29.89;
  - hairpin: 14.02 against 14.52.
  - So traffic costs nothing at the apex. The shortfall against the plan is general.
- **Reading:**
  - every car drives the corners well below its own plan, and the race laps (about 90 s) are about 12% slower than the planned lap (about 80 s);
  - the driver's pace and braking skill act on the plan, so this common shortfall leaves only tenths of a second between drivers;
  - the equal-pace trains follow from that, and so does the absence of closing.
  - **Not yet shown:** whether the shortfall is the controller (speed tracking and braking onset) or a deliberate margin elsewhere.

## 4. What this means

- **Followers do not close because, once tyres are worn, race pace is set by something common to every car, not by the driver.** A faster driver behind a slower one runs at the same speed. The gap law is not the limit.
- **So the next step is not a shorter gap, and not more spec difference.** It is to find why every car drives the corners 7-14% below its own plan, and then let driver skill show in that part.
  - The grip belief is ruled out (3.4).
  - The candidates left are the longitudinal controller (when braking starts, how speed is tracked to the target) and a margin elsewhere.
  - The controller is in the frozen crate sim-driver, so changing it needs the Opus gate and an audit.
- The BoP specs stay available behind `PB2_BOP`. Whether they become the default field is the user's decision.
