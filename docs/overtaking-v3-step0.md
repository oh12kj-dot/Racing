# Overtaking v3, step 0: where speed differences come from today (measurement only, 2026-11-18)

Asked by the user ("現実のレースを参考に、追い抜きを発生させる案を検討して", then "Start with step 0"). No production code changed.

## The proposal (summary)

Passes in real racing come from speed differences that the driver's skill does not make: tyre age, the slipstream (and DRS), car concept, energy, and mistakes under pressure. The proposal has four parts.
- **Car character under BoP:** equal lap times, different strengths. The types are straight-line, cornering, and light with good braking and exits. This is spec data only; sim-vehicle is unchanged.
- **Speed sources the model already has:** the tyre offset from strategy, the aero wake, and mistakes under pressure (behind their switch).
- **Letting a faster car close:** a battle gap near real values (about 0.1 s on straights, 0.3 s in corners), with dirty air kept.
- **Scenes, in order of frequency:** slipstream into a braking zone, a better exit into the next straight, a forced mistake. The defender may make one move and must leave room once overlapped.

**Stages:**
- 0: measure (this document);
- 1: BoP specs (data only) and natural swaps in mixed races;
- 2: scene 1 plus the closing gap (frozen crate, Opus gate);
- 3: scenes 2 and 3.

## Method

- **Races:** the 24 races of `target/pb2-accept-pq3`, code 8bf52eb, the 26-race design without its rerun. Races 7-12 are the mixed field: spec `i mod 4` gives A, B, C, D. Races 1-6 are all spec A.
- **Data:** the `LAPS` lines (each car's lap times; their running sum gives the line crossing times). The script is `tools/overtaking_step0.py <race dir>`, read-only.
- **Specs:** the probe `phase5_variants::probe_spec_stretch_times` (ignored, report only). It integrates `ds / v` along each spec's own speed profile, per straight or corner stretch.
  - This is the planned speed, not the driven one. The race laps are about 90 s against a planned 80 s, because drivers keep a margin.

## Results

**1. Tyres (strategy offset).**
- **Pace step at the stop:** 3 laps before against laps 2-4 after, fuel included. Median 1.14 s per lap (p10 0.25, p90 2.35) over 576 stops.
- **Degradation over the first stint:** median 61 ms per lap (p10 38, p90 148).
- **On the same lap, a car on fresh tyres against one not yet stopped:** median 0.87 s per lap faster.
- **But the two hardly meet.** In 24 races there are 18 such pairs crossing the line on the same lap count, at a median gap of 12.5 s, and none within 1 s.
  - The reason: there is one stop each, in a narrow window (calls within about 7 minutes), and the stop costs about 53 s. So a car comes out among cars that have also just stopped, or far behind the ones that have not.

**2. Followers do not close.** 19,119 same-lap crossings with the car ahead on the road, clean laps only:
- the gap at the line has a median of 1.31 s and a p10 of 0.81 s;
- it is under 0.5 s in 0.7% of crossings and under 0.3 s in 0.2%;
- within 1 s (26%), the follower's lap is no faster than the lead's (median +0.03 s, p90 +0.26 s);
- within 1 s and faster by more than 0.5 s per lap: 6.5 per race, none of them on fresher tyres.

The field runs as trains at the train's pace, about 1 s apart. Real close battles run at 0.2-0.5 s [memory]. Phase 5 found the same (98% of commit checks outside the tow).

**3. Specs: the shape exists, but it is small and not balanced.** Planned time per stretch, against A:

| stretch | kind | B | C | D |
|---|---|---|---|---|
| 273-958 (the main straight, 685 m) | straight | **-0.123 s** | +0.069 | +0.022 |
| 2451-2884 | straight | -0.071 | +0.039 | +0.012 |
| 3661-4023 (to the line) | straight | -0.065 | +0.031 | +0.012 |
| 1-273 | corner | +0.039 | **-0.049** | -0.025 |
| 1428-1616 | corner | +0.023 | -0.029 | -0.015 |
| 1804-1980 | corner | +0.022 | -0.028 | -0.014 |
| **lap** | | **-0.236 s** | -0.013 | -0.044 |

- **On the main straight B gains 0.19 s on C,** about 12 m at 65 m/s, before any tow. **In the first corner complex C gains 0.09 s back,** about 4-5 m.
- **B is faster over the whole lap (-0.24 s)**, so the specs are not BoP-balanced. C and D trade straights for corners at almost the same lap time.
- **In the races, the median clean lap per spec is A 91.12, B 91.23, C 91.17, D 91.22 s.** The cars run in trains, so the specs' differences do not show in their lap times.

## What this means for step 1

- **The speed sources exist, but they rarely meet a car close ahead.**
  - The tyre offset is large (about 1 s per lap) but never meets a rival within 1 s, because everyone stops in the same window.
  - The spec shape is real, but B's 12 m on the main straight equals the lower end of the Pressure gap (12-21 m), and cars are 1.3 s apart, not 12-21 m.
- **The first blocker is the closing, not the scene.** Followers never get within about 0.5 s. A faster car must be able to close to a real battle gap, or nothing downstream fires.
- **Step 1 as planned still holds** (BoP specs, data only), but with three changes:
  - **Balance the lap.** B's -0.24 s must go, so that differences are local.
  - **Measure the swaps with closing in view.** Record the gap distribution per spec pair, not only the passes.
  - **Treat the closing gap (proposal C) as the gate for everything after.** It is a frozen-crate change for step 2.
- **A strategy lever** (a wider pit window, or a choice of one stop or two) would make fresh-tyre cars meet old-tyre cars. That is 6C's area and the user's call.
- **Unverified:** the real-world figures marked [memory]: the battle gaps, and the 5-15 km/h top speed spread in GT3. They need sources before step 1's targets are fixed.
