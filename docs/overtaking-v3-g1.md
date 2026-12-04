# Overtaking v3: G1, the defender gives the corner (Opus contract, 2026-12-05)

Design: [v3 design §4.4](overtaking-v3-design.md#4-part-g-the-fight-second-version-after-the-independent-review), with the prototype's change
(the concession is re-decided until the lines meet). Goes in together with G2 amendment 3
([result](overtaking-v3-g2-result.md#the-registered-m_meet-measurement-2026-12-05-logs-targetpb2-overtake-checkmeetdbg-t2t3stdout-all-dive-evaluations)).
`sim-driver` is frozen: this is the Opus contract. One bounded Opus audit after G2 and G1 are judged.

## Must preserve

- Behind the same switch, `AttackOptions::ownership` (default off). With it off, every digest is unchanged:
  - attacks off: race 1, 15000 ticks, `0x3101e77ebe400a2b`;
  - attacks on: race 3, `0xafdc90af8795acc2`;
  - `pb2_session_equivalence`.
- CRITICAL §5. The defender predicts from its own view only, using the same `ownership_prediction` with the roles swapped.

## Behaviour (with ownership on, in the defender's room logic, `room.rs`, replacing the mirror-rule trigger)

1. **Candidate.** A car behind, whose body the defender perceives clear of its own on the inside (lateral gap at least the two half
   widths), within the set-up window of the zone ahead. A follower still in the defender's path gets nothing; it keeps only the
   ordinary side clearance.
2. **Decision.** Taken each tick from the attacker's perceived state until the defender's predicted path meets the attacker's
   predicted path. The defender predicts the attacker at `Dive`, through the shared function with the roles swapped. It gives the
   corner if `m_hat >= -z_d sigma(v_a)`, with `z_d = 1 - r_defender`.
   - After the meet the decision is kept to the exit, or until the attacker is fully behind (`ds > sum_hl + 2 m`).
3. **Giving the corner.** The defender's lateral target moves to leave the attacker's path to the exit clear: the attacker's offset
   path (its present offset held to the exit) plus `reach` plus 0.3 m, clamped to the corridor. The move uses the production
   transition length. A concession raises no speed bound by itself.
4. **Release.** When the attacker is predicted behind by more than `2 sigma(v_a)` at the meet, before the meet, or once it is fully behind.
5. **Outside car (inside defender).** The inside car leaves a car width at the exit while any overlap remains. This is the existing
   side clearance; no change.
6. **Telemetry.** Counters `concede`, `concede_released`, `no_concede`, and the decision in the overtake trace.

## Rows (with G2 amendment 3, two-car harness `two_car_ownership`, 20 seeds, T2, T3 and hairpin, buckets by realised gap at the lead's onset)

| row | criterion |
|---|---|
| G1-1 | scripted attacker that never moves out: no concession in any run |
| G1-2 | real attacker: no contact in any run with a concession; the lead's median loss to 300 m after the apex reported against the real 0.78 s |
| G2-1 | share of runs with the follower ahead 300 m after the apex falls with the realised gap (pooled, the buckets with at least 10 runs) and is above 0 in the lowest bucket at the hairpin |
| G2-2 | contacts per pass at most 0.09 (pooled) |
| G2-4 | races 1, 3, 10, 12 (26 min): pair incidents and contact ticks not above ownership off; passes, Go / no-Go / give-up, concessions reported |
| bits | as above |

Stop rule of `CLAUDE.md` §4. No row is relaxed without the user.
