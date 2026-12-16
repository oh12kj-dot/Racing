# Design contract: on-screen match for broadcast commentary (Opus, 2026-12-16)

I checked the hypothesis in the code and it holds. `DispatchSpeech` picks the subject from race facts and plays it at once. Director v1 only sees passes after the swap (`T < SwapT` is skipped), so an `UpdateWith` that holds a side-by-side pair or waits out a 3 s/5 s cut rule can miss the call. Nothing holds the shot during the sentence. The "director unchanged" rule in `docs/broadcast-liveliness.md` is withdrawn.

## Approach: requests, gated speech and a sentence lock, with the director on a fixed step
1. **Request:** when a discrete event wants a car-naming call and its subject is not on air, audio posts one request (car, optional second car, score, deadline) and holds the call in one pending slot.
2. **Director follows:** the request becomes a `call` candidate. The director cuts to it under its normal minimum-shot and margin rules.
3. **Gate:** audio speaks only when the director's shot has contained every required car for at least 0.4 s (24 frames). Otherwise it refuses with new drop reason 8 (deferrable). If the deadline passes, the call is dropped. There is no backfill.
4. **Lock:** while a car-naming clip plays (from clip start to end + 0.3 s, at most 8 s), the director may not cut to a shot that loses a locked car. At `MaxShotS` it changes angle within the same story and keeps the cars (trackside when two cars are locked). No aerial shot during the lock. Seek and manual mode release the lock.

**Why the alternatives lose:**
- Gating audio alone drops about 70% of named calls, so it fails the call-count floor and the user's liveliness requirement.
- Having the director follow alone cannot stop a sentence when the camera leaves mid-line.
- Delaying speech without a lock still breaks when the director cuts during the sentence.

**Determinism:** the director today runs once per render tick with `In.T = PlaySeconds`, so its state depends on frame timing. At 1x, `UpdateDirector` will instead step the director once per recording frame, with `T = F/60`, and record the shot per frame in a ring buffer. Audio reads the shot for each frame it dispatches. The director sees a request only from posting frame + 15, so the order inside one tick does not matter. A tick that spans 15 frames or more is logged as `dir_hitch`. Determinism is claimed only for runs with zero hitches. The gate uses the director's shot, not `IsOnScreen`, because `IsOnScreen` depends on the camera at render rate and is used only for measurement. At other speeds or while paused, the director steps once per tick as today; no speech happens in those modes anyway.

## Rules per call class
Required set R is the subject plus the second car for two-car lines.

| Class | R | Request (score / urgent) | Deadline from the event |
|---|---|---|---|
| Pass, PassFront, UpInto | passer | 75 / yes | existing 4.5 s, top 3: 7 s |
| PassFrontHot | passer + passed | 75 / yes, pair framing | same |
| LeadChange, LeadChangeHot, LeadPit | new leader | 78 / yes | 8 s |
| FastestLap | car | 68 / yes | 12 s |
| LaunchGain | car | 68 / yes | its 9–32 s window |
| FinalLap | leader; Hot adds P2 | 68 / yes | until the leader passes 0.35 of the lap |
| PitEntry | car | 66 / yes | 6 s |
| LeadPressure, Closing, PackBattle, GapChasing | pair | 58 / no | 4 s, condition rechecked every frame |
| LeadClear | leader | 58 / no | 4 s |
| Incidents, including retirement (now gated) | car | none (incident stories already exist) | existing windows |
| BackUnderway, DownTo | car | none | existing |
| Winner | winner | 80 / yes | Finish + 30 s |
| Second, Third (tail callout) | that car | 70 / yes | 10 s after it crosses the line |
| Quiet fills | the named car must be on air; leader gap and fastest-lap recap lose their exemption | never request | none |
| Pit comparison | `V.A` | none | existing GameMode gate tightened to `V.A` in Car or Car2 for 0.4 s; lock applies |

- **Two-car lines:** the implementer builds the pair list from the bank text. Any wording that refers to a second car ("behind", "ahead", "nose to tail", "between", "chasing", "alongside") is pair-required. The list goes into the results doc. A pair call that cannot get its pair may fall back to the plain single-car cue only if all of that cue's wordings are single-car; otherwise it is dropped.
- **Finish:** the director gets a new `finish` candidate (score 90, urgent). Car is the leader; Car2 is P2 if it is less than 1.5 s behind. It runs from the leader's last lap with 12 s or less to the line until Finish + 4 s. It uses only current state. `RaceFinish*` is not delayed, but it is measured with R = {leader}.
- **Lines naming no car** (green, format, pit window, quiet analyst lines, laps to go, margin, W4 closing lines): unchanged and not gated.
- **Manual, cockpit and replay:** no broadcast speech (unchanged), no requests, no lock, pending slot cleared. Radio is unchanged.
- **Priority:** the existing order stands (a waiting top-3 pass beats an incident). Quiet fills stay blocked while anything is pending.

## Effect on director acceptance (`docs/director-v1.md`)
- `call` and `finish` candidates are urgent, so A8 exempts them.
- A1 (cuts of 3 s or more) and A4 (longest shot 12.1 s or less) must still pass; the lock never extends a shot.
- A2 and A3 must be at least the baseline (confirm 7/8, swap 6/8).
- A5–A7 and A9–A13 must pass. `-SelfTest` must pass, with these new checks:
  - a request cuts no earlier than 3 s;
  - the lock blocks a cut that loses a locked car;
  - at `MaxShotS`, the lock keeps the cars;
  - the lock expires;
  - requests are ignored in manual mode.
- Cut count is recorded only; A10 governs it.

## Measuring "match"
On every rendered frame while a broadcast clip plays, GameMode logs `voice_vis frame cue r1 r2 vis1 vis2 shot_car shot_car2 kind`.
- **Visible(c)** = `IsOnScreen(c)`, or the shot is onboard with car c.
- **Onset:** all of R visible at clip start + 0.3 s.
- **Coverage:** the time-weighted share of the clip with all of R visible.
- **Matched:** onset visible and coverage of 0.8 or more.

The 4 seeds are 1812594824, 1, 2, 3, all at 1x, auto director.

## Pass criteria (pre-registered)
- **M1:** pooled matched share of 90% or more, and at least 85% in every seed.
- **M2:** zero calls with coverage below 0.3 in all seeds.
- **M3:** every class with 3 or more calls is at least 75% matched.
- **M4 (floor, so the fix cannot pass by going silent):**
  - total calls per seed: 34 or more;
  - car-naming calls: at least 80% of the same seed's baseline;
  - pass-class calls pooled: at least 70% of baseline;
  - fastest-lap calls pooled: 10 or more;
  - longest silence from green to finish: 45 s or less.
- **M5:** two runs per seed with zero `dir_hitch` produce identical `voice_cast` lines and identical per-frame shot logs.
- **M6:** the broadcast-liveliness invariants I1–I8, I10 and I11 still pass. I9 is replaced by the director criteria above.

The new measure is first run on the current build to give the baseline. That baseline is recorded, not used as a pass condition.

## Implementation steps
0. **Measurement:**
   - add `FRaceAudio::SpeakingSubject()`;
   - log `voice_vis` in `ARaceSpectatorGameMode::Tick` after `RaceAudio.Update` (about line 1785);
   - in `tools/check_voice_semantics.py --broadcast`, compute onset and coverage;
   - take the baseline.
1. **`UpdateDirector` (around line 3852):**
   - frame-step loop (more than 30 frames counts as a jump);
   - `BuildDirectorInput` gets `Out.T = F/60`;
   - fill the per-frame on-air ring;
   - `AimCamera` and the HUD stay once per tick.
2. **`FDirectorInput`** (`RaceDirector.h`): add `Request{Car, Car2, Score, bUrgent, Id}` and `Lock{Car, Car2, UntilT}`.
3. **`FRaceDirectorV1::BuildCandidates`:** add `EStory::Call` and the `finish` candidate.
4. **`UpdateWith`:** apply the lock filter before every cut branch.
5. **`KindFor` and `Cut`:** pair calls use trackside, no aerial or onboard while a pair is locked.
6. **`DirectorSelfTest.cpp`:** add the new checks listed above.
7. **`FRaceAudio`:**
   - `SetBroadcastContext` takes a per-frame view;
   - `PendingPass` becomes a general `FPendingCall`;
   - add the gate in `PlaySpeech` (reason 8) and the lock output;
   - in `DispatchSpeech` the calls listed above post a request or wait;
   - `DispatchIncidents`: gate retirements;
   - `DispatchQuiet`: rules 2 and 4 require on-air;
   - `DispatchWrapUp`: W1 and W3 post requests.
8. **Pit-comparison gate** in GameMode (around line 1804).
9. **Docs:** update `director-v1.md` and `broadcast-liveliness.md` with this contract, results and ledger.

## Risks
- Requests may crowd out the director's own stories (watch A5, A6, A7).
- The lock delays an urgent incident cut by up to 8 s. The incident story's 6 s hold usually survives this.
- Pair framing can fail when the two cars are far apart, causing M1 misses.
- Fewer calls could break M4; the fallback is longer deadlines, never a looser gate.
- Per-frame stepping adds cost (A13 allows 1 ms at p95).
- O1, a note published at the live edge, remains open.

**Implementer:** Sonnet, effort high. The design is fixed, but per-frame stepping and request ordering are subtle.
**Audit:** a bounded Opus audit (medium) is required. This changes director behaviour, the public `FDirectorInput` and the determinism contract across subsystems.

## Revision 1 (Opus, 2026-12-16): first failed verification, pre-registered next fix
**Result 1:** M1–M3 pass (105/107 matched). M4 fails: total calls 34, 34, 31, 28 (s2 and s3 below 34); car-naming calls 81 %, 91 %, 74 %, 66 % of baseline (s2 and s3 fail); longest silence 58.5 s in s3 (365–429 s). No `dir_hitch`. All four fixed runs returned exit code -1 (under investigation).

**Causes (from the traces):**
- Non-urgent requests are almost never served: of 153 score-58 requests the director cut to the call 2 times (score 68–78: about 80 %). In about 54 % of the 4 s windows the director did cut, but to another battle (battle candidates score 60–74 and do not tire); `MaxShotS` re-cuts the same story; the normal branch needs a 12-point margin.
- `Want` keeps the first-seen time, so a fact that stays true is never asked about again once its deadline has passed.
- The settle frames for incidents are not a main cause (1 reason-8 incident drop in four seeds).
- Battle-class lines account for 19 of the 31 lost car-naming calls.

**Fix (the gate, `MinShotS`, `NormalCutS`, both margins, the urgent branch and the hold-pair rule are unchanged):**
- **R1, director:** only when `UpdateWith` is already cutting through the normal-margin branch, the `MaxShotS` / `OnboardMaxS` / `HeliMaxS` branch or the rig-lost re-cut, the cut goes to an open non-urgent request when: it passes `Allowed` and `Keeps`; the shot is not locked; the shot does not already show the request's cars; neither the current story nor the branch's target is a Pass, Incident, Pit, Finish or Grid story, urgent, or in a swap window.
- **R2:** the deadline for LeadPressure, Closing, PackBattle and LeadClear goes from 4 s to 13 s from first wanted; the fact is still rechecked every frame.
- **R3:** a want whose deadline has passed restarts when the same fact is still wanted 20 s or more after that deadline.
- **R4:** only urgent wants block quiet fills (replaces "Quiet fills stay blocked while anything is pending").

**Director acceptance:** cut times are unchanged, only the target changes (A1, A4 unchanged; A8 holds through `Allowed`; A2, A3 protected by the exclusions). Watch A5, A6, A7, A10.

**Diagnostic (recorded, not a criterion):** share of score-58 requests served by a `call:` cut, expected 60 % or more.

**Pass criteria:** M1–M6 unchanged. A second M4 failure means Opus reviews the whole design first. Any change to the M4 floor is a user decision.

## Revision 2 (Opus, 2026-12-16): second failed verification, whole-design review
**Result 2 (R1):** M1–M3 pass (109/111 matched). M4 fails: totals 35, 34, 31, 31; car-naming 86 %, 91 %, 71 %, 74 % of baseline (s2, s3 fail); silence 34 s or less (pass). Score-58 requests served by a `call:` cut: 13/124 (predicted 60 % or more). M5: the runs before this differ by 1–2 frames after the flag; revision 1 runs, four in parallel, logged `dir_hitch`.

**Review:** pulling the camera to an off-screen battle fights the director (pair holds up to 12 s, the lock during speech, urgent side-by-side cuts). Of 53 first cuts that did not serve a request, 23 fell inside a lock and 22 came under 5 s; 56 requests met no cut. The real gap is in the bank: the director shows mid-field battles in 70 % of shots, but the only broadcast line for a nose-to-tail mid-field pair is the quiet fill `CastGapChasing` (I4, 40 s apart or more). Battle-class calls fell from 47 to 33. The gate, the lock, the frame-stepped director and R1–R4 stay.

**Fix (two parts, attributed separately):**
- **R5, on-screen battle line:** new cue `CastOnAirBattle` (108), presenter only, four wordings without leader, position or duration claims, chaser named by a forced callout, pair-required, in the scorer's `NAMED_CUES` and "pair" class, not a quiet fill. Spoken in broadcast, while no clip plays, when: the shot is a `battle:` or `pack:` story showing both cars, settled 0.4 s; the two cars are adjacent in position, same lap, both racing, 1.5 s or less apart; 6 s or more since the last clip ended, 15 s since the last R5 line, 40 s since R5 named that pair; no urgent want open and no pass, incident, fastest-lap or pit call pending. Priority 1, tried after the other battle checks and before the quiet fills. Trace `voice_story ... beat=6`.
- **R6, deterministic clip end:** `ClipEndFrame = start frame + ceil(samples × 60 / rate)`. Broadcast dispatch (busy, `ClipEndedAt`, cooldowns, wrap-up, quiet) uses only it. The mixer starts a newly dispatched clip after the previous one's samples have run out, so none is cut. `voice_request_end` is logged.

**New invariant I12:** R5 lines 15 s apart or more, the same pair 40 s, starting 6 s or more after a clip ends, logged pair adjacent and within 1.5 s.

**Predictions (pre-registered; a replay of the revision 1 traces gave 12, 11, 13, 14 R5 opportunities):** R5 lines 5–12 in every seed; totals 37 or more in every seed; car-naming calls 29 or more in every seed; pass-class calls pooled within ±2 of revision 1; R5 matched 90 % or more; the two runs of every seed identical including the wrap-up. **Falsifiers:** fewer than 4 R5 lines in a seed (check the trigger evidence before any patch); pass-class calls down by more than 3.

**Runs:** one game at a time; runs with `dir_hitch` do not count for M5.
**Pass criteria:** M1–M6 and I12 unchanged. A failure only on the M4 floor goes to the user, with the numbers.

## Audit ledger (Opus, medium, 2026-12-16; C1–C7 on 6ec55b09..234bb955)
C2, C4–C7 pass. Adopted:
- **M-1 (C1):** after a game-thread stall the lock could end while the line was still audible. The lock now holds while the mixer still plays the locked clip (8 s cap).
- **X-1:** an open request kept its old score and urgency when another want for the same cars took over. It is now re-posted under the same id.
- **X-2:** the final-lap request expired 4 s after the first attempt; it now lasts while the leader is inside 0.35 of the lap.

Not fixed (recorded):
- **M-2 (C3):** pit comparison view and pit-crew readiness are read once per tick, so in multi-frame ticks a pit shot can differ by a frame. Both inputs depended on the render tick before this change and affect pit shots only (the comparison exists only in 8-lap races). Determinism at 1x is therefore claimed for one frame per tick.

## Revision 2a (2026-12-16): R5 spacing, decided before the final runs
**Result 2 (R2, four seeds one by one):** M1–M4 and I12 pass (car calls 152/157 matched, none lost; totals 43, 40, 41, 45; car-naming 40, 37, 38, 42; pass-class 25; fastest 13; silence 19 s or less). Missed prediction: R5 spoke 13–16 times a race (predicted 5–12), four wordings of one thought about every 28 s.
**Change:** R5 lines 25 s apart or more (was 15 s); I12 follows. A greedy filter of the R2 traces gives 9, 10, 9, 12 lines. Criteria unchanged; all seeds are run again, twice each, for M1–M6.

## Revision 3 (Opus, 2026-12-17): director criteria failed, whole-design review
**Result 3:** the director rows of `director-v1.md` were first run on the fix after revision 2a (seed 1812594824): A2 4/8 (floor 7/8), A3 5/8 (floor 6/8). Pre-fix run of the same race: 7/8, 6/8. Other rows passed.

**Cause:** single-car commentary calls took the picture from a developing battle or pass (3 of the 4 lost done windows). The swap misses at 99.25/99.68 are an indirect timing effect of an earlier score-58 redirect.

**Fix (director only; audio, scores, deadlines, gate and lock unchanged):**
- **R6:** a call below pass weight (score under 75) does not break a held pair, and does not take the picture from a pass, incident, pit, finish, grid or urgent story. The request stays open; if its deadline passes first it is dropped.
- **R7:** a pass in its swap window, with neither car on screen, takes the picture from a running battle (after the minimum shot; never under a lock or from a pass, incident, pit, finish or grid shot).

**Pass criteria:** A-rows unchanged, then M1–M6 and I12 again on four seeds, twice each.

## Final results (2026-12-17, bank 1936, revision 3 with master `5091b92d`)
Director run, seed 1812594824: A2 7/8, A3 7/8 (pre-fix 7/8, 6/8); A1 0 short cuts, A4 12.00 s, A5 .741 (availability .997), A6 .188, A8 0, A10 4.85 s, A11 8 wide; self-test 0 failed; same race digest, NaN 0.
Four seeds, two runs each: voice_cast, voice_shot and voice_request lines identical, no `dir_hitch`, invariants OK.

| | std | 1 | 2 | 3 |
|---|---|---|---|---|
| car-naming calls matched | 33/34 | 29/29 | 32/33 | 33/36 |
| all calls | 39 | 35 | 38 | 40 |
| longest silence s | 20.1 | 22.0 | 24.4 | 20.2 |
| CastOnAirBattle lines | 12 | 10 | 9 | 10 |

Pooled matched 127/132 (96.2%), lost 0; pass-class 23 (floor 21); fastest 11 (floor 10).
A13: two packaged runs each, alternating, against the shipped `7f062eb1`: wall p95 17.83/17.56 ms before, 18.09/17.49 ms after (mean +0.09 ms); director 0.11 ms in both. `-nosound` runs, so mixer cost is not in this figure.
Before the fix the same measure gave 18/138 (13%).

Judgement ledger for revision 3: Opus diagnosis and design adopted as written. No criterion was loosened.
