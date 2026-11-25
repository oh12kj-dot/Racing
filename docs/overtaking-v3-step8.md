# Overtaking v3 step 8: full code review, what was found, the new plan (2026-11-25, Opus)

Request: check that the whole program is a suitable racing simulator, remove what is not needed,
then think again about overtaking. All production code was read (physics, track, line, driver,
race control, session; math and the WASM / FFI wrappers by their interfaces). Nothing in this document
changes behaviour yet: the tyre change below was an experiment and is reverted
(`docs/evidence/overtaking-v3/tyre-combined-slip-experiment.diff`).

## 1. Review: what holds

The CRITICAL invariants hold in the code: the AI outputs controls only, laps come from ticks, fixed
240 Hz physics (wheels 960 Hz), derived random streams acting on causes, `s`-based track,
`VehicleState` written by `Vehicle::step` only, the core knows no rendering. Braking is realistic:
mean decel 15-17.7 m/s^2 in the heavy zones at 0.88-0.95 of the tyre limit (`braking_use`, braking
skill 1).

## 2. Defects found, by weight

**D1 (physics, frozen `sim-vehicle`): the combined-slip formula takes the lateral force away at small
slip angles under power.** `tyre.rs` computes `fy = fy0(alpha) * |sa| / sigma`: each pure force at its
own slip, then scaled. With drive slip present and a small `alpha`, the lateral stiffness falls to a
fraction (the force grows with `alpha^2`: a dead band around straight ahead). The documented formula
(ARCHITECTURE, phase-1b) has it too. Effects:
- **Every car weaves on a straight, always:** +-0.2 m, 1.3 s period, 0.5 g rms and 0.8 g peak of
  `v * yaw rate`, with the drivers' noise off (`weave`). The old note "lightly damped +-0.2 m, 1.7 s"
  of 2026-10 (`lateral-controller-redesign.md`, fixes item 3) was never explained; this is it.
- The yaw rate of the weave makes the traction cap cut the throttle (to 0.00-0.44) when a car pulls
  out, which costs 2-4 m by the braking point (the F1 row that failed literally, step 7 section 7).
- Discriminating check (reverted): the similarity form (both forces at the combined slip `sigma`,
  split by direction; identical for pure slip, never above `mu N`). The weave is gone (residual yaw
  rate 0.1 -> 0.005 rad/s in the stability spec, the cases read all pass), lap 0.56-0.85 s faster,
  pull-out cost 1-2 m.
- Cost: every calibration downstream moves. 4 races of 26 min with it (attacks and F1 on): passes 1
  against 5, attack entries 66-84 against 95-125, engagement-pair contacts 1 in total against 11, but
  excursions over the limit (9-10 a race, limit 6) in 3 of 4 races: the corner mistakes (A2) were sized
  on the old tyre (not traced). So the fix is necessary for realism and does not by itself bring passes.

**D2 (driver): the attack is decided by a question real drivers do not ask.** A commit needs a closing
speed on the straight that reaches overlap before the braking point, a guaranteed retreat behind the
lead at the conflict station (bail-out), and an abort unless the front axle reaches the mirror by
**turn-in**. In one race (84 attacks) there were 191 ticks alongside in total. Real passes start 0.24 s
behind and the passed car loses its time in the same sector.

**D3 (driver): the passed driver has no reason to lose time.** There is no defending and no conceding
behaviour except "leave room" once the mirror is reached; real passed cars lose 0.78 s in the sector.

**D4 (line): the inside is too good.** With the corrected tyre a car 3 m inside at the hairpin is
0.12 s faster than on the reference line at the same driving (it is the minimum-curvature line, not the
fastest; the car is at 0.86 of the profile speed at turn-in). A pass could be too easy in places once
D2 is fixed; it must be checked first.

**D5 (session): the grid is not a qualifying order.** Start order and pace are unrelated in the races
used for the comparison. Real races start in qualifying order.

Smaller, recorded, not proposed now: no friction in car contact and no damage; no off-line grip
(marbles); no penalties, no safety car; the demo session runs one spec (no BoP); `wet_skill`,
`defending_skill`, `overtaking_skill` are not used; the driver's own state is delayed by the reaction
time (humans predict themselves); the pit-exit return (F1b, step 7 section 13).

## 3. How many metres a dive gains (the measurement step 7 asked for)

`dive_gain` (solo against the same car on the line; corrected tyre; the brake plan scaled by f through
the zone; +3 m inside). Metres gained at turn-in / apex / +100 m after the apex:

| corner | f 1.05 | f 1.10 | f 1.15 | f 1.20 |
|---|---|---|---|---|
| T2 (s 1390) | +0.8 / +2.3 / +3.8 | +2.8 / +3.7 / +5.7 | +3.2 / +4.1 / +6.2 | on the road |
| T3 (s 1795) | +0.2 / +2.0 / +3.2 | +1.4 / +3.3 / +4.0 | +1.4 / +3.6 / +4.3 | on the road |
| T5 (s 2810) | no gain (fast corner) | | | |
| hairpin (s 3190) | +0.8 / +5.7 / +14.0 | +2.0 / +7.1 / +15.7 | +3.8 / +10.2 / +6.9 (6.5 m wide) | leaves the road |

Part of the hairpin gain is D4. With the present tyre the numbers are lower and the pull-out costs 2-4 m
before them: the earlier conclusions (v2 F2 "cannot reach the mirror by turn-in", v3 steps 2 and 7) were
measured on the defective tyre and are open again.

Reading: a car 0.2-0.25 s behind at the braking point is about 3 m (front to front) behind at the
hairpin apex speed and 6-7 m at T2. A 7 m (hairpin) or 4 m (T2) gain by the apex puts it alongside at
the hairpin and half alongside at T2. Passing there is physically possible, decided by braking, not by
closing speed on the straight. Not yet shown with two cars.

> The plan below is replaced by `overtaking-v3-design.md` (2026-11-25).

## 4. The plan (each step its own contract, rows before any run, switch off = bitwise)

1. **T1 tyre:** the similarity combined-slip form. Opus gate (frozen physics), audit, re-freeze of the
   pinned digests with labels, then the calibrations that the change moves, against the real values
   they were set to: wear and temperature (6A bands), the size of the corner mistakes against the real
   rate of 8 m excursions (stage C), pace spread 1.01-2.75 %, consistency 0.20 s, tow. Then the 26 races.
2. **F1 and F1b together on the new tyre:** flat out on the straights; the pit-exit return waits while a
   car is alongside or closing (gate T).
3. **D4 check:** the time of a car 2, 3, 4 m inside per corner; if the inside is faster, the line or the
   entry speed is corrected before any dive is enabled.
4. **B4 the dive, decided by the predicted place at the apex.** At the approach to a heavy zone the
   follower predicts both cars to the apex (the lead with its observed braking, itself at its own limit:
   driver skill and risk give f, 1.00-1.10) and goes inside when it predicts an overlap there, instead
   of the closing-speed, bail-out and turn-in-mirror conditions. It can back out until the braking point
   and, after that, pays with a wide, slow corner if it misjudged (causes: perception error and the
   existing late-brake error; no new random result).
5. **B5 conceding and defending:** the car ahead sees the nose beside it at turn-in and gives the inside
   up, braking for its own line outside; a defender may move once to the inside on the straight, by
   `defending_skill`.
6. **D5 the grid from a simulated qualifying order** (pace plus the lap-to-lap scatter).

Judged by real data: passes per 100 car-laps 3.12 (IMSA GT), conversion at a gap under 0.5 s 8.4 %,
sector losses of both cars (0.08 / 0.78 s), and the stage C incident rates. The definition of
"alongside" is taken from the published FIA / SRO driving standards before B5 is written.
