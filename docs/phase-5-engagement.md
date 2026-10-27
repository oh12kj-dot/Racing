# Phase 5 — Engagement design contract (Overtaking / Defending / Side-by-side)

2026-10-25. **OPUS DESIGN CONTRACT: APPROVED for slice P5-1. Later slices are
approved in outline and are refined per slice.** This contract unfreezes
`crates/sim-driver/**` for the Engagement behaviour only. `crates/sim-vehicle/**`
stays frozen. ARCHITECTURE.md §7 is refined by ADR-0009 (DECISIONS.md).

## Starting facts (Phase 4 evidence)

- **No passing today.** The 24-car 60-minute races produce **0 overtakes**.
  Followers hold a time gap of about 0.75 s and never attempt a pass.
- **Slipstream and dirty air exist** (`sim-core/src/wake.rs`: `cd_mult`,
  `cl_front_mult`/`cl_rear_mult`). Followers already see `cl_front_mult` down
  to 0.90.
- **Owner-aware lateral path** (`lateral.rs`, from B2): `OffsetPath` /
  R5B settling, owner tag, interruption, geometry gate G (`check_geometry`)
  and traffic gate T (`check_traffic`). It is reused rather than duplicated.
- **Priority** is Avoidance > BlueFlag > Scenario. Phase 5 inserts Engagement:
  **Avoidance > BlueFlag > Engagement > Scenario**.

## Must preserve

- CLAUDE.md §5 invariants. AI outputs are controls only. No lap-time
  randomisation. Fixed step and determinism. Station math goes through
  `wrap_s`/`signed_delta_s`. Ranking is unchanged.
- Abilities shape behaviour only through thresholds and accuracy (ARCHITECTURE
  §6 table). No ability changes `v_max` directly.
- No new RNG stream. Existing perception noise may be reused, but no new
  draws are added to existing streams unless a slice contract says so.
- Lateral motion only through `LateralPath` transitions, with heading ≤ .15 rad.
  Instantaneous lateral jumps are impossible by construction (S-03 criterion).
- Existing Following, wake, Avoidance, B2, envelope, rate-limit and lock-release
  behaviour. A car with no engagement opportunity behaves exactly as before.
  That is bitwise when no slice changes it, and the slice says so explicitly.

## D1 — Engagement is a per-driver belief (ADR-0009)

ARCHITECTURE §7 describes a *shared* Engagement object, but also requires
independent perception for attacker and defender ("片方の誤認から接触が
創発しうる"). These conflict: a shared mutable object leaks one driver's
intent to the other. Decision:

- Each Driver holds its own `EngagementBelief { role: Attacker|Defender,
  opponent: CarId, phase, side, corner, phase_entered_at }`. It is built only
  from that driver's delayed perception.
- A world-level `EngagementLog` (for telemetry and the future Director) is
  **derived** from both drivers' read-only beliefs every tick. It is never fed
  back to any driver.
- Phases are `Assess / Setup / Commit / Alongside / Resolve / Aborted`, as in
  ARCHITECTURE. Each phase has a minimum dwell (hysteresis). Dwells are fixed per
  slice.

## D2 — Attacker phases (outline)

| Phase | Enter | Behaviour | Leave |
|---|---|---|---|
| Assess | in Following on the same lead for ≥ 1.0 s | evaluate the next straight: predicted gain from closing speed with slipstream over the straight, compared with the needed distance `gap + Σ lengths + margin_commit` | Setup if the gain is positive; FreeAir/Following if the lead is lost |
| Setup | gain > 0 and the next braking point ≥ `L_out(v) + d_setup` ahead | hold the slipstream: stay behind with \|Δt\| ≤ 1.0 m of the lead's line | Commit at the pull-out point; back to Assess if the gain becomes ≤ 0 |
| Commit | remaining distance to braking ≥ `L_out(v)`, side space ≥ width + margin, gates G and T pass (lead not exempt) | OffsetPath to the chosen side (inside of the next corner preferred, then outside), owner Engagement | Alongside on overlap; Aborted if space is lost before overlap (R5B settling) |
| Alongside | \|Δs\| < Σ half lengths | space obligation (D4); the planner's offset-curvature speed profile sets the braking point | Resolve when ahead by Σ half lengths + 5 m, or Aborted when behind by the same |
| Resolve | ahead | checked return to the line (gates G and T, B2 Return machinery) | FreeAir |
| Aborted | — | checked return behind the lead, then Following | Assess after a minimum dwell of 3.0 s |

## D3 — Defender (outline; slice P5-3)

- **Trigger:** an attacker is perceived behind within the following range and
  closing.
- **1 move rule:** at most **one** defensive lateral move per straight, toward
  the inside of the next corner. There is no move while its own brake is
  above 0.2 or inside the braking zone. There is no move toward an attacker
  that already overlaps. Returning toward the racing line is allowed once.
- **Space:** when alongside, the defender leaves the space set by D4.

## D4 — Space obligation when alongside (slice P5-4)

Both cars keep `|t_self − t_other| ≥ Σ projected half widths + s_min`, where
`s_min = 0.5 m + 0.5 m·(1 − risk_tolerance)`. Neither car may push the other
beyond `limit_bounds` minus the yaw-projected half width.

- The inside car takes the inside offset line.
- The outside car keeps its offset to the corner exit.
- Each returns to the line through the checked return when it is clear.

## D5 — Ability mapping (engineering values, fixed per slice before runs)

| Ability | Effect |
|---|---|
| `aggression` | `margin_commit = 5 m + 10 m·(1 − aggression)` |
| `racecraft` | abort sensitivity: abort Commit if side space drops below width + `1.0·(1 − racecraft)` m before overlap |
| `defending_skill` | defend trigger range factor `0.8 + 0.4·defending_skill` |
| `overtaking_skill` | `d_setup = 60 m − 30 m·overtaking_skill` |
| `risk_tolerance` | `s_min` (D4) |

These values are design choices, not results. Changes require a dated
amendment.

## Slices and acceptance

- **P5-1 (this contract, detailed):** EngagementBelief and EngagementLog
  types; Attacker **Assess** and **Setup** only, which means slipstream
  positioning with no lateral commit. Telemetry is part of the slice.
  - Setup may set a lateral target only toward the lead's line (|Δt| ≤ 1.0 m),
    through an owner-Engagement OffsetPath. Gates G/T must pass, otherwise it
    stays in Assess.
  - Tests:
    - unit tests for the phase logic, dwell and the gain evaluation
    - a two-car straight fixture where the follower enters Setup and lowers
      its |Δt| to the lead
    - no change in behaviour when no lead is followed (golden tests)
    - re-frozen digests listed old → new
- **P5-2:** Commit / Alongside / Resolve / Aborted on straights, to meet
  **S-03**: a straight pass using slipstream, through Assess→Setup→Commit,
  with no instantaneous lateral move.
- **P5-3:** Defender with the 1 move rule, to meet **S-06**.
- **P5-4:** corner battles, inside and outside, with space obligation, to meet
  **S-04** (contact rate < 15%), **S-05** and **S-07**.
- **P5-5:** race-level acceptance. It is preregistered then, and re-runs S-08,
  B2 v7 and the TASK-4-9 criteria with overtakes allowed.

Every scenario fixture is committed before its run. Evidence-first handling of
failures applies, and no constant is tuned after results. Acceptance is by test
(TESTING.md scenario criteria). Every result states that it is not a proof.

## Amendment 1 (2026-10-25, Opus, after P5-1)

The [P5-1 results](phase-5-p5-1-results.md) are retained: the scripted fixture
passed, and there was no re-freeze. Evidence: unscripted Following never
produces a positive gain (−19 to −29 m over 10 configurations, and no Setup
entry in the TASK-4-9 races). Following keeps the gap at ~0.75 s, which is
beyond the wake's effective range. The closing speed it leaves is ≈0, so
neither the slipstream benefit nor the measured closing can be positive.
That is a design defect of the Assess input, not a tuning issue.

1. **Potential pace.** Assess uses a *potential* closing speed in place of the
   Following-limited one:
   - The closing term is `mean over the next straight of max(0,
     v_profile_ego(s) − v_lead_perceived)`. This is ego's own speed profile,
     including its `pace` ability, so it expresses
     `vehicle_performance_delta`.
   - The slipstream benefit is evaluated at the **Setup gap**
     `g_setup = MIN_GAP_M + 0.30 s·v` (centre gap), not at the current gap.
   - `margin_commit` is unchanged.
2. **Close-up in Setup.** While in Setup and on the straight (speed profile not
   decreasing ahead), the Following target gap becomes
   `min(normal target, g_setup)`. Leaving the straight, at the braking point,
   restores the normal target. Longitudinal control stays inside the existing
   Following controller; only its target gap changes.
3. **Answers to the P5-1 questions:**
   - Gate T excludes the lead in Setup. In Commit the lead is **not** exempt:
     lateral clearance to the lead is required.
   - Wake lateral separation is 0 beyond 1.0 m: confirmed.
   - The 0.5 s Assess dwell applies on every entry.
   - EngagementLog is derived on demand: confirmed.
4. **Fixture P5-1b.** An **unscripted** two-car run with no scripted brake
   event:
   - The lead has `pace` 0 and the attacker `pace` 1, with both other
     abilities as in P5-1.
   - It runs for 120 s.
   - Predicates: at least one Setup entry; in Setup the centre gap falls below
     the normal target and reaches `g_setup` + 5 m or less on a straight;
     `cd_mult` in Setup is below 1.0; no contact.
   - Also report the Setup entry count in TASK-4-9 R1 and R2, without a
     threshold.

   Commit the fixture before the run. The scripted P5-1 fixture stays as it is.

## Amendment 2 (2026-10-25, Opus, after P5-1b)

[P5-1b](phase-5-p5-1b-results.md) is retained: P1, P4, P5 and P6 passed, P2 and
P3 failed. Two defects, both traced to evidence:

- (a) **The close-up was confined to the straight.** On the straight both cars
  are acceleration-limited, and the gap (34–42 m) exceeds the normal target, so
  a lower target gap cannot act. ARCHITECTURE §7 defines Setup as "前コーナー
  脱出で有利を作る / スリップストリーム位置取り", which places the close-up in
  the **preceding corner and its exit**, not on the straight.
- (b) **The potential closing compared ego's potential with the lead's current
  speed.** That gave ≈22 m/s, against ≈0 realised. The lead also accelerates.

Replacements:

1. **Close-up throughout Setup.** While in Setup, in any section, the Following
   target-gap time is `min(normal, 0.30 s)`, with the existing `MIN_GAP_M`
   floor. Dirty-air penalties remain physical. The cap ends on leaving Setup
   (Commit in P5-2, Abort, suppression or lost Following), not at a braking
   point.
2. **Held-up closing.** Assess closing is ego's own held-up deficit: the mean,
   over the last 5 s of Following, of `max(0, v_target_free − v_target_used)`.
   It is non-zero only while the Following term binds. This uses only ego's own
   planner signals, so no knowledge of the lead's intent is needed. The
   slipstream benefit stays at `g_setup`, and `margin_commit` is unchanged.
3. **Answers to the P5-1b questions:**
   - `v_ego` with corner margin and confidence: confirmed.
   - The TASK-4-9 re-evaluation literals stay as history and are not
     re-registered.
   - The scripted P5-1 fixture is retired as superseded history: it stays
     ignored and its evidence is kept.
4. **Fixture P5-1c.** Same setup as P5-1b (unscripted, lead pace 0, attacker
   pace 1, 120 s). Predicates:
   - at least one Setup entry
   - during Setup, a centre gap of `g_setup + 5 m` or less is reached at some
     point (any section), and the centre gap at the next straight's start is
     below the normal target
   - `cd_mult` below 1.0 in Setup
   - no contact
   - repeatable

   Commit it before the run. Also report the TASK-4-9 R1/R2 Setup counts, the
   minimum centre gap in Setup and contacts by kind, without thresholds.

## Amendment 3 (2026-10-25, Opus, after P5-1c)

[P5-1c](phase-5-p5-1c-results.md) is retained: FAIL on P2 and P3. Every Setup
tick was on a straight. Setup ended there when the gain on the **remaining**
straight dropped to ≤ 0, so the close-up never reached a corner. The gain was
evaluated on the wrong straight.

1. **Target straight.** Assess and Setup evaluate the gain for the **target
   straight**: the next full straight that begins after the next braking point.
   While still on a straight, that is the straight after the upcoming corner.
   It is never the partly consumed current straight. Its length and time come
   from the reference speed profile, as before.
2. **Latch.** At Setup entry the target straight is latched by its start
   station. Setup persists through the braking zone and the corner. It is
   re-evaluated only at the latched straight's start.
   - At that point it either stays in Setup (the gain for the latched straight
     is still positive) or returns to Assess.
   - The braking point at that straight's end is the Commit decision point
     (P5-2).
   - Leaving the latched straight without Commit returns to Assess.
3. **Exits.** Abort, suppression or lost Following end Setup anywhere, as
   before. The 1.0 s minimum dwell remains.
4. **Close-up.** The close-up (Amendment 2) therefore applies through the
   corner before the latched straight.
5. **Fixture P5-1d.** P5-1c's setup and predicates, plus one: at least one
   Setup phase contains corner ticks (speed profile decreasing). Commit it
   before the run. Report TASK-4-9 R1/R2 without thresholds.
6. **Cycle limit.** If P5-1d also fails P2 or P3, the next step is a bounded
   diagnostic. The question is whether the attacker can physically reach
   `g_setup` behind this lead at all (abilities, dirty-air downforce loss and
   corner speeds). That diagnostic comes before any further behaviour
   amendment.

## Amendment 4 (2026-10-25, Opus, after P5-1d and the reachability diagnostic)

[P5-1d](phase-5-p5-1d-results.md) is retained: FAIL on P2 and P3. The
[reachability diagnostic](../crates/sim-core/tests/diag_p5_reachability.rs) (4cc1db0)
shows the attacker **can** reach `g_setup`:

- It is 5.6% faster in free air, mostly through corner speed.
- A free-pace shadow closes at +2.2 m/s on straights.
- Wake on and wake off give identical gap traces.

The limiter is the Following longitudinal law,
`v_target = min(v_free, v_lead + 0.6·(gap − target))`, combined with the
proportional throttle law (≈2.3·(v_target − v)/v). Together they cut straight
acceleration from about 1.33 to 0.65–0.92 m/s², so the gap reopens on every
straight. Changing only the target gap, as Amendments 1–3 did, cannot remove
that.

1. **Setup longitudinal target.** While in Setup, the Planner's Following term
   is replaced by
   `v_target = min(v_free, f1_kinematic_v_cap(...), v_hold)`.
   - `f1_kinematic_v_cap` is the existing F-1 cap (planner.rs), which keeps the
     stopping-distance guarantee.
   - `v_hold = v_lead + 0.6·(gap − g_setup)` only when `gap ≤ g_setup + 5 m`,
     and +∞ otherwise.
   - All other caps (corner, envelope, wake, lock release, blue-flag cap) stay
     min-composed as before.
   - Outside Setup, Following is **unchanged**, so Phase 4 acceptance is
     preserved. The 0.30 s time-gap cap of Amendment 2 is superseded by this
     rule.
2. **Fixture P5-1e.** P5-1d's setup and predicates. Commit it before the run.
   Also report the TASK-4-9 R1/R2 numbers (Setup counts, minimum centre gap in
   Setup, contacts by kind, rear-end outside windows, criterion 3 centre),
   without thresholds.
3. **If P2 or P3 still fail**, report with traces. No further amendment is made
   without new evidence.

## Amendment 5 (2026-10-25, Opus, after P5-1e)

[P5-1e](phase-5-p5-1e-results.md) is retained: FAIL on P2 and P3. New evidence:

- In Setup, `v_used = v_free`, so the Setup target was never the limiter.
- Setup entries happen only on straights (1400 of 1409 ticks). At every entry
  the lead was already 2.6–4.0 m/s faster.
- The attacker had been held by the ordinary Following law through the
  preceding corner, in Assess. That law costs the corner-speed advantage the
  diagnostic measured (6–11% higher minimum corner speeds).
- Four of five Setup phases ended by **lost Following / belief drop**. The gap
  grew past the Following exit range, so Setup could never reach the corner
  where the attacker is faster.

1. **Setup owns its opponent.** Once Setup is entered, the opponent is latched
   and tracked from the full delayed snapshot while the centre gap is at most
   `FOLLOW_SEARCH_MAX_M` (120 m). Losing the Following *mode* no longer ends
   Setup. These still end it:
   - the gap exceeding 120 m
   - the opponent no longer ahead
   - suppression (Avoidance or Blue Flag)
   - the latched-straight rules of Amendment 3
2. **Setup's longitudinal rule** (Amendment 4) applies in every section,
   corners and braking zones included. That is where the attacker's pace
   advantage lies.
3. **Assess persistence.** In the same way, Assess keeps its opponent through
   a Following-mode loss while the gap is at most 120 m, for up to 10 s, so it
   can re-enter Setup on the next target straight.
4. **Instrumentation.** Report, per Setup phase, the attacker's and the lead's
   speed relative to each car's own free-air speed at the same station. Use
   the free-air laps from `diag_p5_reachability`. This settles whether any
   residual straight-line deficit remains.
5. **Fixture P5-1f.** P5-1e's setup and predicates. Commit it before the run.
   If P2 or P3 still fail, the instrumentation above is the evidence for
   the next ruling.

## Amendment 6: Opus redesign proposal after six P5-1 failures (2026-10-25)

The user asked that Opus propose a solution if failures continue. P5-1b through
P5-1f failed on the same predicates (the gap never reaches `g_setup`). The
evidence converges:

- **The faster car has the speed.** It is 5.6% faster in free air, with 6–11%
  higher minimum corner speeds (diag 4cc1db0).
- **Assess holds it back in the corners.** It is held by the ordinary Following
  law there. P5-1f entered Setup at **0.861** of its own free-air speed, at a
  straight start right after such a corner. It then only recovered toward
  0.989 along the straight, with `v_used = v_free`, while the lead ran at
  0.999.
- **Setup never starts early enough.** It is gated by a *predicted pass gain*
  on a straight, so it starts at straight entry when the deficit is already
  built in. The gain estimate is noisy, which made Setup rare: one phase in
  120 s in P5-1f.

**Diagnosis of the design.** "Close up behind a slower car" and "decide to
attempt a pass" are different decisions. The contract bundled both into
Setup's predicted-gain gate. A real driver who is held up applies pressure
everywhere on the lap first, at the closest safe distance and especially in
corners. Only after that does a pass opportunity appear.

**Proposal (supersedes Amendments 1–5 for the entry into close following;
their safety pieces are kept):**

1. **New Attacker phase `Pressure`,** between Assess and Commit. Setup becomes
   a sub-state of Pressure on the target straight.
   - **Enter:** after held-up evidence alone. The Following term must bind
     (`v_target_used < v_target_free`) for at least 50% of the last 5 s, with
     the same lead. **No gain prediction is involved.**
   - **Leave:** when the held-up evidence stays below 20% for 10 s, the gap
     exceeds 120 m, the opponent is no longer ahead, or Avoidance or Blue Flag
     suppresses it.
2. **Longitudinal rule in Pressure, everywhere** (corners, braking zones and
   straights): `v_target = min(v_free, f1_kinematic_v_cap, v_hold)`, where
   `v_hold = v_lead + 0.6·(gap − g_close)` applies when `gap ≤ g_close + 5 m`.
   - `g_close = MIN_GAP_M + T_close·v`, with
     `T_close = 0.20 s + 0.20 s·(1 − aggression)`. This replaces `g_setup`.
   - Opponent tracking is as in Amendment 5.
   - The F-1 cap keeps the stopping-distance guarantee.
   - Dirty air stays physical, so following through fast corners is naturally
     harder.
3. **The gain estimate moves to Commit only (P5-2).** At each braking point
   in Pressure, Commit is evaluated using the realised closing and the
   slipstream in the preceding straight. The Assess→Setup gain gate is
   deleted. Setup's lateral move to the lead's line (|Δt| ≤ 1 m) happens on
   straights within Pressure, through gates G and T.
4. **Fixture P5-1g.** The same two-car setup. Predicates:
   - Pressure is entered.
   - Within 2 laps of entry the centre gap reaches `g_close` + 5 m or less.
   - The attacker's corner speed ratio to its own free-air speed in Pressure is
     at least 0.95.
   - `cd_mult` is below 1 on a straight.
   - No contact, and the run is repeatable.

   Also report the TASK-4-9 R1/R2 results: Pressure counts, minimum gaps,
   rear-end and contacts by kind.
5. **Stop rule.** If P5-1g fails its gap predicate, the **user is informed
   before any further amendment**. Opus will then present options, including
   accepting a simpler overtaking model.

Rationale: this separates a physically grounded behaviour (pressure by a faster
car) from a predictive decision (when to attempt the pass). The evidence shows
the prediction was the gate that kept failing. Phase 4's Following is
unchanged outside Pressure.

## Amendment 7 (2026-10-25, Opus ruling after P5-1g)

The [P5-1g results](phase-5-p5-1g-results.md) are retained.

**The redesign worked for its main goal.** Pressure is entered on held-up
evidence, and the gap reached `g_close` + 5 m within 0.48 lap (P2 PASS). It went
as low as 8.43 m, and slipstream became real (`cd_mult` minimum 0.873). There
was no contact. Rulings:

1. **P3: the preregistered reading counts → FAIL** (0.9485 against 0.95,
   corner ticks outside the hold band). The literal reading (0.9521) is
   reported but does not override the spec. Physical interpretation: a car
   held at the lead's pace through a corner exits at the lead's speed. Both
   cars are power-limited on the straight, so that exit deficit persists along
   the straight (attacker 0.942 of free air) and the gap reopens. This is the
   real-racing reason attackers *back off before the last corner* to gain exit
   speed. That tactic is Setup's ARCHITECTURE meaning ("前コーナー脱出で
   有利を作る") and belongs to P5-2, not to more P5-1 amendments. P5-1 is
   closed as **PASS on the close-following goal, FAIL on P3**, with the exit
   deficit handed to P5-2.
2. **B2 fixture #4 regression (blocking, fix now).** The passer in Pressure and
   Setup aligned itself to the yielding car's off-line offset and stayed behind
   it, so the yield could not work. Lapping is public race information: the
   timing screen shows it. Rule: **no Engagement against an opponent whose
   confirmed laps are lower than ego's**. The passer keeps Phase 4 behaviour
   there (Following / Avoidance / B2). The value is read from the same
   race-public data the authority wiring uses. If the Driver has no such input
   yet, a read-only per-car `laps_down` flag is added to the observation.
3. **`world_to_track` fallback (Opus-approved sim-track change, separate
   commit).** After the existing 8 fixed-point steps, if `|g| > 1e−9`, continue
   with up to 8 damped Newton steps `s −= g / max(1 − κt, 0.25)` with the same
   4 m clamp. Converged cases stay bitwise unchanged, because the fallback only
   runs when the current loop did not converge. This removes the known
   hairpin and off-track non-convergence (diag 7b1f4e7), which is the stop
   condition that fixture #4 tripped. Re-freeze the affected digests and list
   them. The fixture #4 regression must be resolved by item 2 on its own.
   Verify that with item 2 alone first, then add item 3.
4. **Minimum-gap safety check.** The races reached a 3.66–4.14 m centre gap in
   Pressure. Report the lateral offset and the minimum bumper clearance at
   those events. Two cars aligned laterally (|Δt| < width) at a centre gap below
   the car length would be an overlap. That must be confirmed impossible, or
   reported as a blocking finding.

Verification: unit tests for item 2 and item 3; B2 fixtures v5–v7 #4 pass again
(item 2, then items 2+3); the full workspace; the TASK-4-9 R1/R2 report with
the item 4 analysis. Then P5-2 (Commit with exit-speed Setup) is designed by
Opus.

## P5-2 contract (2026-10-26, Opus): straight-line pass, S-03

**Scope.** A pass completed **on a straight, before its braking point**. There
are no braking duels in this slice: no inside or outside attack into a corner
(that is P5-4) and no defending (that is P5-3). This keeps the slice inside
what the Phase 4 safety machinery already covers. The defender's Following
lane filter (|Δt| < 2.5 m) ignores an attacker that is ≥3 m aside. Gates G and
T and the B2 checked-return machinery are reused.

Lessons from P5-1 are binding here. Every trigger uses **measured** quantities
from ego's own perception. No gate depends on a predicted gain that cannot be
observed.

1. **Pass straight.** A straight (speed profile non-decreasing) whose length is
   at least `2·L_out(v_end)`, where `L_out` is `offset_transition_length` at the
   straight's end speed. This leaves room for a pull-out and a return. It is
   computed from track data only.
2. **Exit setup (the back-off tactic).** In Pressure, in the corner that leads
   onto a pass straight, the hold gap is `g_exit = g_close + c_corner·t_corner`
   instead of `g_close`.
   - `c_corner` is ego's **realised** closing speed in corners during the last
     20 s of Pressure while the hold was not binding. It is perceived, and 0 if
     there is no sample.
   - `t_corner` is the time from that corner's braking point to its exit along
     ego's own profile.
   - The aim is to reach the corner exit still closing instead of stuck at the
     lead's speed (P5-1g P3: the exit deficit). With `c_corner = 0` the
     behaviour is identical to P5-1g.
3. **Commit (pull-out decision).** It is evaluated each tick on a pass straight,
   in Pressure, while the distance to the braking point is at least
   `L_out + d_complete`, with `d_complete = 2·Σ half lengths + 5 m`. Commit when
   all three hold:
   - The required gain is reachable:
     `(gap − Σ half lengths) + 2·Σ half lengths + 5 m ≤ (closing_1s + Δv_slip)·t_brake − margin_commit`.
     - `closing_1s` is the realised closing over the last 1 s.
     - `Δv_slip` is the existing slipstream benefit estimate at the current gap.
     - `t_brake` is the distance to the braking point divided by v.
     - `margin_commit` is from D5 (aggression).
   - A side exists. The target offset is the lead's perceived t ± (Σ projected
     half widths + `s_min`). The side with room within `limit_bounds` is used,
     and if both have room, the side of the next corner's inside. Gates G and T
     must pass, with **the lead not exempt**.
   - Avoidance, Blue Flag and lapped-opponent suppression are all inactive.
4. **Alongside on the straight.** The lateral offset is held (latched side) and
   the speed is free pace (`min(v_free, other caps)`). The F-1 cap is not
   applied against the lead while laterally clear. Gate T is revalidated every
   tick. A T failure triggers an R5B settling interruption, as in B2.
5. **Resolve.** When ego is ahead of the lead by `Σ half lengths + 5 m` *and*
   the distance to the braking point is at least `L_ret`, start a checked return
   to the racing line. This uses the B2 Return gates G and T with no exemption
   for the passed car. The pass is complete when the return is complete.
6. **Abort.** At the **abort station** `s_brake − L_ret − 5 m`, Abort if
   Resolve's condition is not met.
   - Ego lifts: its cap becomes `v_lead − 2 m/s` with a 6.0 m/s² ramp.
   - It returns **behind** the lead with a checked return. It must not return
     while overlapping (the B2 Amendment 9 rule).
   - It then goes back to Pressure after a 3 s dwell.

   A braking duel is never entered. If the overlap persists into the braking
   zone, the existing Avoidance and F-1 logic are the backstop. That case is
   counted as `AbortLate`, and every `AbortLate` is reported.
7. **Telemetry.** Phase, side, `closing_1s`, `Δv_slip`, the required and
   predicted gain at Commit, and `c_corner`/`g_exit`. Counters: commits,
   completed passes, aborts, `AbortLate`, settlings.

**Acceptance (S-03, TESTING.md).** "スリップストリームを使い、
Assess→Setup→Commit を経て成立。瞬間的な横移動なし". Fixture P5-2a, committed
before it runs:

- **Setup:** the same two cars as P5-1g (lead pace 0, attacker pace 1), 360 s,
  unscripted.
- **Predicates:**
  - ≥1 completed pass (a lead change by passing), through
    Pressure → Commit → Alongside → Resolve.
  - `cd_mult` < 0.95 at some Commit-phase tick.
  - Lateral motion only through `LateralPath`, with heading_add ≤ .15 rad on
    every tick.
  - No contact, and 0 `AbortLate`.
  - Repeatable.
- **Race-level report** (TASK-4-9 R1/R2, no thresholds): overtakes, commits,
  aborts, `AbortLate`, contacts by kind, rear-end outside windows, criterion 3
  centre.

Constants: `d_complete`, the abort station formula, the `v_lead − 2 m/s` lift,
the 3 s dwell, and `margin_commit`/`s_min` from D5. They are fixed here and
not tuned after results.

**Stop rule (from the user's instruction).** If P5-2a fails twice, Opus
proposes a redesign before any further amendment, as was done for P5-1.

## P5-2 Amendment 1 (2026-10-26, Opus ruling after P5-2a, first failure)

[P5-2a](phase-5-p5-2a-results.md) is retained: FAIL on P1/P2 (0 commits in the
fixture). R1 and R2 had 66 and 67 commits, all aborted from behind, with 0
contacts. The evidence points to two contract defects:

- (a) **Commit far outside the tow.** All race commits came at a gap of about
  34 m, from a transient corner-exit `closing_1s` of about 3.4 m/s. After the
  pull-out, `cd_mult` was 1.0 and the gap grew (31.8 → 52.6 m). A straight
  pass needs the tow: real attackers pull out **late, from the slipstream**.
- (b) **Gate T treated the lead like ordinary traffic.** It used Σ half
  lengths **+ 10 m** longitudinally, so it refused the very pull-out from
  close behind (a 30 m gap was refused) that a pass requires. That left a
  40–46 m window, which is outside the wake.

Also, an Abort with a 2 m/s lift cannot clear an overlap before braking. This
is the reviewer-style finding from unit tests.

1. **Tow condition.** Commit additionally requires `gap ≤ g_close + 5 m`
   (centre), measured, on the pass straight.
2. **Gain from measured closing only.** The condition becomes
   `(gap − Σ half lengths) + 2·Σ half lengths + 5 m ≤ closing_1s·t_brake − margin_commit`.
   `Δv_slip` is dropped from the condition: while in the tow, `closing_1s`
   already contains the tow's effect, and the benefit fades on pull-out. It is
   kept as telemetry only.
3. **Gate T for the lead during Commit and Alongside.** For the latched lead
   only, the longitudinal conflict margin is Σ projected half lengths, with no
   +10 m. The lateral margin is Σ projected half widths + `s_min`. The
   per-time reach model is unchanged. All other cars keep the standard gate T.
4. **Abort timing.** The abort station is moved earlier by `d_drop = v·t_drop`,
   with `t_drop = (2·Σ half lengths + 5 m)/(5 m/s)`. The Abort lift becomes
   `v_lead − 5 m/s`, with the same 6.0 m/s² ramp, so an overlapping attacker
   drops behind before `s_brake − L_ret − 5 m`. The never-return-while-
   overlapping rule is unchanged.
5. **Fixture P5-2b.** P5-2a's setup and predicates. Commit it before the run.
   This is the second attempt under the stop rule: if P5-2b fails, Opus
   proposes a redesign before any further amendment.

## Opus redesign proposal after P5-2b (stop rule, 2026-10-26)

[P5-2b](phase-5-p5-2b-results.md) is retained: FAIL on P1/P2, with 0 commits in
the fixture and in both races. 96.8–98.1% of Commit evaluations were outside
the tow. That is the second P5-2 failure, so no further amendment is made
without this proposal.

**Diagnosis across P5-1 and P5-2.** The cars have identical power and drag.
The attacker's whole pace advantage (5.6%) comes from **corners and braking**:

- It closes about 65 m per lap there.
- It carries about 4 m/s more into corners and brakes later.

On straights both cars are power-limited. Each time the attacker follows
closely through a corner, it exits at about the lead's speed. Dirty air
(`cl` loss up to 10%) costs it a little more. From there it **cannot** hold the
tow: it averages 0.943 of its free-air speed on straights, against 0.9995 for
the lead, and the gap reopens to 30–44 m. The slipstream (up to 15% drag
reduction) is too weak to overcome that. This is physics, not a decision
bug. **In this vehicle and track model a straight-line pass between equal
cars is not physically available.** In real racing this is why passes between
equal cars happen under braking, and why series add DRS.

**Proposal (recommended: A + B):**

- **A — Make the braking-zone pass the primary overtake (reorder Phase 5).**
  The attacker's real advantage is used where it exists.
  - From Pressure, on the approach to a corner, it pulls out of the tow onto the
    inside line.
  - It brakes at its own (later) inside-line braking point.
  - It completes the pass at corner entry or mid-corner.
  - This needs the space obligation (D4), so the defender does not turn in on
    an attacker alongside. The defender's awareness of an alongside car is
    required first: perception of a car alongside, not only ahead.

  The work merges P5-2's Commit/Alongside/Resolve/Abort machinery (kept) with
  P5-4. S-04 (contact rate < 15%) becomes the next acceptance. The risk is
  higher: corner contacts are possible. The mitigation is D4, Avoidance and
  the space-check gates.
- **B — Validate the existing straight-line machinery (S-03) with a genuine
  straight-line delta.** A vehicle-data variant `gt_proto_b` gets +5% engine
  power and no code change. Different cars are a legitimate racing condition
  (BoP/classes), and abilities still never change `v_max`, which is
  CLAUDE/ARCHITECTURE-compliant. The fixture P5-2c is preregistered with
  attacker = `gt_proto_b`. This shows that the P5-2 pull-out → alongside →
  resolve chain works when the physics allows it.
- **C (not recommended): strengthen the slipstream model** (raise the
  `wake.rs` constants). It would change accepted Phase 4 physics (S-02) and
  would be calibration toward a desired outcome.
- **D (fallback): accept "no straight passes between equal cars"** and do A
  only.

The user decides the scope trade-off between B, which adds a vehicle variant,
and D. A is needed in every case.

## Amendment 8 (2026-10-27, Opus): corner gap for every corner in Pressure

The diagnosis of the mixed-field hairpin touch (`lateral-controller-redesign-results.md`
§11) found this sequence:

- The follower in Setup/Pressure held a 0.46 s gap into a corner where it is
  faster (`c_corner` 6.76 m/s, `t_corner` 3.2 s).
- Its perceived lead speed lagged (−2.4 against −9.4 m/s relative). Both cars
  braked at the same rate, so a 9–10 m/s difference lasted through the whole
  braking zone and closed 22.7 m.
- The existing exit-setup extra gap `c_corner·t_corner` (21.6 m, almost exactly
  the loss) was never requested. It applied only to corners leading onto a
  pass straight, and `corner_run` was evaluated only from the braking point,
  when no gap can be opened any more.

Rule (supersedes P5-2 contract item 2 where they differ):

1. In Pressure and Setup, the hold gap is `g_close + c_corner·t_corner` for
   **every** corner ahead, not only those leading to a pass straight.
2. The corner is detected **ahead** of time. `corner_run` is evaluated at
   `s + v·T_OPEN`, with `T_OPEN = 2.0 s` (fixed), so that the gap is opened before
   the braking point.
3. `c_corner` remains the measured value. With no measurement (0) the rule is
   inert, as before.
4. Fixtures v10: re-place #3 and #8 from the rule's own geometry, flag-free
   only, with predicates unchanged. In #3 the hazard must lie on the yielder's
   actual Outward/Hold path, and in #8 the passer must be closing at delivery.
   Commit v10 before its run.

Verification: unit tests. Then TASK-4-9 R1/R2 and the mixed field (criteria
1–4 plus counts), B2 v10, P5-2c, and the stability spec. Failures are
reported, not tuned. Then the independent Opus audit follows.

**Amendment 8 refinement (2026-10-27, Opus).** The first implementation
evaluated a single look-ahead point `s + v·T_OPEN`. As that point crossed
between adjacent decreasing profile runs, the extra gap flapped between 18.5
and 27.4 m tick to tick. The target speed flapped with it, and in the 24-car
grid test a fast following car touched the erratic Pressure car (zero-
tolerance corridor breach, 0.02 m). The test is **not** rebased. Rule:

- `exit_extra = max(c_corner·t_corner)` over **every** corner run whose start
  lies in `[s, s + v·T_OPEN]`, and the current run, if the car is in one.
- The extra gap may **increase immediately** but may **decrease** by at most
  2.0 m per second, so the hold target changes smoothly.

Constants are fixed here. The late perception of a lead by the following car
(`gap=None` until 11 m at −20 m/s) is recorded for the audit and not changed
here.

## Amendment 9 (2026-10-27, Opus, after the corner-gap re-acceptance)

Results at 885c7f6 (`lateral-controller-redesign-results.md` §12):

- **Rear-end contacts are 0** in R1, R2 and the mixed field. Criterion 3 passes
  on the accepted centre-gap definition.
- **Criterion 1 fails narrowly in R2 and mixed.** Car 21's rear-right wheel is
  1.001–1.035 m beyond the limit at s≈280 (corner exit onto the long straight).
  This is not yet diagnosed.
- **P5-2c fails P4 with a new contact in the hairpin.** The attacker, 7.3 m/s
  faster at a 22 m gap entering the braking zone, could not shed the closing
  speed. The F-1 cap bound only once the perceived lead deceleration crossed
  2 m/s². That estimate lags by the perception delay plus the 0.2 s window, and
  by then the required deceleration exceeds the tyre limit.

1. **Braking-zone guarantee.** When ego's own speed profile decreases within the
   next `v·T_OPEN`, and ego is **not laterally clear** of the lead, F-1 assumes the
   worst case `a_lead = a_f`: the lead may brake as hard as ego can.
   - The cap is then `v_cap² = v_lead² + 2·0.5·g_eff`, so ego cannot carry more
     than a marginal speed excess into a corner behind a car it would hit.
   - "Laterally clear" means |Δt| ≥ Σ projected half widths + `s_min`. In that
     case the existing (perceived-deceleration) F-1 applies, which keeps the
     P5-4 braking-zone duels possible.
2. **Diagnose** car 21's exit at s≈280 (R2 tick 24685, mixed tick 30128). Record
   the cause and a minimal fix candidate, but do not change it in the same
   commit as item 1 (one causal variable at a time).
3. Then re-run R1, R2, the mixed field, P5-2c and B2 v10. #8 stays FAIL as
   recorded: it is a fixture limit, because no flag-free seam-crossing layout
   exists.

**Amendment 9 correction (2026-10-27, Opus), replacing item 1.** As written,
item 1 capped any aligned follower at about `v_lead` whenever a corner was
within 2 s, whatever the gap (`v_cap² = v_lead² + 2·0.5·g_eff`). About 35% of
the lap meets that trigger, so even passers 100 m behind could not close. It
broke B2 delivery preconditions and one grid-start spin test (stopped
uncommitted; scratchpad `a9`). That formula was wrong: assuming the lead brakes
as hard as ego does **not** require ego to stay at the lead's speed. It requires
ego's stopping distance, including its reaction lag, to fit inside the lead's
stopping distance plus the gap. That is the standard responsibility-sensitive
longitudinal safe distance:

`v_cap² = v_lead² + 2·a_f·(gap − FOLLOW_MIN_GAP_M − v·tau_f)`,

where `tau_f` is the existing F-1 reaction term (preview delay plus pedal
lag). The bound holds when the lead brakes at `a_f` while ego reacts `tau_f`
later.

- It applies whenever ego is **not laterally clear** of the lead, in every
  section and with no corner trigger, for both the Following and Pressure
  leads.
- It is min-composed with the existing F-1. When laterally clear, only the
  existing F-1 applies.
- At equal speeds it binds only when `gap < 6 m + v·tau_f`. At large gaps it
  never binds, so closing from far behind is unaffected.
- In the P5-2c case (29.6 against 22 m/s at 22 m) it binds before the braking
  zone, at about 26.9 m/s.

Item 2 (the s≈280 diagnosis) and item 3 are unchanged.

**Amendment 9 second correction (2026-10-27, Opus): a latent Avoidance latch defect.**
With the safe-distance rule, the 24-car grid start deadlocked at the hairpin.
The diagnostic shows that Avoidance can keep its hazard latch on a car that is
now **behind** ego (`ds < 0`) after ego has passed it. The car ahead then caps
its speed at about 0.97× that rear car's speed. Meanwhile the passed car
follows it under the safe-distance cap, and both speeds decay to 0. The latch
code is unchanged since Phase 4, and HEAD only avoids the deadlock because the
field arrives faster.

1. **Fix (`decision.rs`, Avoidance hold).** Release the latch when the latched
   car is entirely behind ego, `ds < −Σ projected half lengths`. A car
   entirely behind is not a forward hazard; the rear car's own driver owns that
   separation. A car still overlapping alongside keeps the latch.
2. **Order, one variable per commit.**
   - Commit A is the latch fix alone, on HEAD: workspace behavioural tests
     pass, plus the re-freeze table.
   - Commit B is the safe-distance rule on top.
   - If commit A alone changes any behavioural result, stop and report.
