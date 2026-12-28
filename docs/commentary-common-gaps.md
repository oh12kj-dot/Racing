# Commentary common gaps (items 1-11) — design contract

Opus, 2026-12-17. User request: "共通の差異について、全て実装案を検討し、反映まで進めてください"
(implement every difference common to F1 and GT3 broadcasts, from the 2026-12-16 comparison doc).
Builds on `docs/broadcast-liveliness.md` and `docs/screen-match.md`; their rules still hold unless changed here.
`crates/**`, `RaceDirector*`, `sim-vehicle` and `sim-driver` are not changed. No speech except at 1x; no
backfill after seek/pause; selection stays a hash of frame + seed. Never state a fact the recording,
the roster or the yellow-flag display does not support.

Bank: **2292 clips** (`--count`), cues 109-122 (`ECall::CastContact` .. `CastStartedFrom`, `Count`=123),
cast slots 0-209. Older banks still play: a missing clip or slot refuses the call (drop reason 1).

## Status of the 11 items

| # | Item | Done here | Notes |
|---|---|---|---|
| 1 | Talk volume and silence | yes | phase-based fill spacing, more fill topics (items 5, 7, 9) |
| 2 | Screen match | already | `docs/screen-match.md` (96.2%); every new named cue keeps the on-air rule |
| 3 | Contact / flags | contact + yellow | penalties and safety car need sim support first; not spoken |
| 4 | Team radio in the broadcast | yes | on-air car only, never cuts a clip |
| 5 | Question and answer | yes | CastAskBattle, CastAskLate, CastAskTyres |
| 6 | How cars are named | yes | full callout first, surname only within 240 s |
| 7 | Kinds of numbers | yes | lap time, pit stop seconds |
| 8 | Intensity curve | yes | Early / Middle / Closing phase |
| 9 | Background facts | yes | nation, team, grid slot from roster and recording |
| 10 | Pit-lane reporter | yes | own voice (am_eric / bf_lily) |
| 11 | Japanese audio | no | out of scope until the user decides |

## Item 3: contact and yellow
- **Notes** (GameMode `NoteContactsAndYellows`, end of each scanned frame after green):
  - `FRaceIncidentNote` gains `Kind` 6 Contact and 7 Yellow and `Car2` (INDEX_NONE unless contact).
  - Contact: a car's Grime contact record changed against the previous frame (same test as `RaceImpactFx`),
    the car is running, and the nearest other running car is within 8 m along the track (lap-wrapped)
    and 3.5 m across. One note per car pair per 10 s. **Limit**: the solver keeps only the strongest contact
    so far, so a later weaker touch is not seen. The pair is a proximity guess; the line never names a cause.
  - Yellow: `FRaceYellowFlags::Scan` (the display's own scan) starts listing a stopped car. Once per
    activation (bitmask, car ids < 32). Nothing before green + grace or at/after the finish (Scan's rules).
- **Calls**:
  - CastContact (pair cue, urgent class, named): window 4 s, waits 1 s; both cars on air; dropped if an incident
    is pending for either car; >=12 s after the last incident call; >=45 s since either car's last incident call;
    same pair >=90 s. Does not reset incident spacing, so a following spin or retirement is still called.
  - CastYellow (not named, urgent class): window 20 s, once per car; waits for no pending incident or contact;
    >=12 s after the last incident call. Not on-air bound: it describes the flag shown on the timing tower.
  - Banned-word lint: "contact" is allowed only in CastContact lines, "yellow"/"flag" only in CastYellow
    (`BANNED_ALLOWED`). Ordinary contact lines never claim damage, fault or a penalty. Only the separate recorded-steward cues 202–205 can report review or an actual sanction, with exact displayed-tick and on-screen evidence.
  - Wrap-up: a contact note involving a podium car makes the race "not clean".

## Item 4: radio inserts
- Triggers, only for `OnAir.Car`, racing, >=20 s after green: pace call changed to PUSH or SAVE; leader laps to
  go 2 (races of 4+ laps) or 1 at the line; a personal best that is not the overall fastest lap.
- `DispatchRadioInsert`: window 8 s; pace still the same; >=60 s between inserts; car on air; no clip playing;
  >=6 s after the last clip; no pending pass, incident, contact or yellow. Plays the car's own radio clip through
  the broadcast channel (`InsertCar`, crew from `RaceRoster::RadioCrewOf`), then the follow line
  (CastRadioPush / Save / Laps / Best) after 0.45 s. Inserts never cut a clip. Trace `voice_insert`.

## Item 5: question and answer
- CastAskBattle (pair): quiet fill, gap < 1 s between the on-air pair; at most 3, >=90 s apart.
- CastAskLate: leader laps to go 1-2, lead >= 2 s, once.
- CastAskTyres: once, lap 3 or later, dry only.
- All are quiet fills (rules below).

## Item 6: naming
- A named call speaks the full callout (number + surname) if the car's last full callout was >=240 s ago
  (`BroadcastLastFull`), otherwise the surname only. Incident calls keep the forced callout.
- Team names: item 9.

## Item 7: numbers
- CastRecapTime: fastest lap time in three slots (minutes, seconds, tenths), lap times 60.0-239.9 s;
  falls back to the old recap when outside range or a slot is missing. Value is `FastestLap` from the record.
- CastStopTime: stationary time of a pit stop on air, from SIM_PIT_STATIONARY, rounded to whole seconds,
  2.5-40.5 s; window 6 s.

## Item 8: intensity curve
- Phase: Closing when race laps > 1 and leader laps to go <= 2; Early when lap <= 1; otherwise Middle.
- Fill spacing (time since the last fill): 28 / 24 / 16 s. Hot spacing 20 s, 12 s when Closing.
- Closing widens the gap under which a front pass or lead change is called hot (.6 s -> .9 s) and the final-lap
  nose-to-tail gap (.5 s -> .8 s), so hot calls come more often near the end.

## Item 9: background
- `DispatchBackground`: on the on-air main car, >=60 s after green, at most 4 per race, once per car.
  Order rotates by hash: nation (`RaceRoster` nation, slots 170-185), team (slots 186-209, fixed per car id),
  started from (grid position from the recording, P slot).

## Quiet fills (common)
Order inside `DispatchQuiet`: ask battle, battle gap, ask late, lead gap, laps to go, recap time / recap,
big mover, background, ask tyres, generic quiet line. A fill needs >=12 s after the last clip ended and
the phase spacing since the last fill.

## Checker invariants (`check_voice_semantics.py --broadcast`)
- Contact: note within 4 s; both cars on air; >=12 s after an incident call; 45 s same-car rule; pair 90 s.
- Yellow: note within 20 s; once per car; >=12 s after an incident call.
- Radio insert: insert car == call car; on air; >=60 s apart; follow cue in the follow set or none.
- Fill spacing by phase (traces without `phase=` keep the old 40 s); hot spacing 12 s in Closing.
- CastRecapTime slots decode to the recorded fastest lap within 0.05 s.
- Every named cue still obeys the on-air rule of `docs/screen-match.md`.
- `--self-test` covers each rule with an accepted and a rejected case.

## Verification on KJPC (2026-12-17)
- Fixed before release: `RacePhase` rename (compile error C4458); packaging filename check did not accept the new
  `castnum-` slots (`lm`, `ls`, `lt`, `n<code>`, `k`).
- `cargo test --release` 1142 passed, 0 failed (no crate changed after). Checker self-test OK. Editor and Shipping built.
- Broadcast traces, seeds 1812594824, 1, 2, 3 at 5 and 8 laps: invariants OK in all 8; no director hitch.
  Screen match 93.8-98.4% (floor 90%; previous release 90.6-100%). Longest silence 15.3-22.8 s
  (previous 20.2-69.5 s; the target of about 15 s is not met in every race). Calls per race 42-71 (previous 35-61).
- Never fired in these 8 races: CastAskLate, CastRadioPush, CastRadioSave. Not listened to by a person.

## Review ledger (Opus audit of the merged diff, 2026-12-17)
C1 memory, C2 reset, C3 old banks, C6 Python/C++ consistency passed. All five findings accepted and fixed:
F1 follow line lost with an all-male cast; F2 laps to go from the on-air car's own laps; F3 insert did not wait
for a pending yellow, late-race question ordered after the lead gap; F4 contact wordings claimed "wheel to wheel"
and "both still going"; F5 battle question worded as defence after the chaser's name. No recheck round (the fixes
are local; the traces above were recorded after them).
Noted, not changed: stop-time line does not check urgent wants; a pause or speed change resets the 60 s insert
spacing; yellow and stop time keep only the latest pending car; two tyre/yellow wordings are not tied to data.

2026-12 の commentary-variety で置き換え: 埋め草の段階別の間隔（Item 8 の 28/24/16 s）と Quiet fills の順番は、`-SimAppNoTopicScore` のとき以外は点数で選ぶ仕組みに置き換えた（`docs/commentary/design-contract.md` 2節）。名前付きの埋め草の呼び出しは 45 s（急ぎの文は 25 s のまま）。
