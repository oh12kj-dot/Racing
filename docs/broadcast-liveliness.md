# Broadcast commentary liveliness (P1-P5) — design contract

Opus, 2026-12-16. User-approved scope: all of P1-P5; Japanese audio excluded.
Director source (`RaceDirector*`) and `crates/**` are not changed. Radio behaviour is not changed.
Never state facts the recording does not support. No speech except at 1x; no backfill after seek/pause.
Selection stays a hash of frame + seed.

## Shared plumbing
- **Incident notes**: GameMode appends `FRaceIncidentNote{int64 Frame; int32 Car; uint8 Kind; bool bMinor; uint8 Dnf;}`
  in `ScanIncidents` at the frame of detection; never changed or reset afterwards. Kind: 0 off, 1 spin,
  2 slow, 3 retired, 4 end (incident closes), 5 turned (first |yaw| >= 1.57 in an open incident),
  Each of off/spin/slow/turned is noted once per activation when it first shows (so a kind change inside one
  incident has its own note; there is no separate upgrade note). Audio must not read `Incidents` (worker-progress dependent).
  Audio consumes notes with `Frame == I`; after `ResetSpeech` the cursor jumps past the current frame.
- **On-air context**: `SetBroadcastContext(FRaceAudioOnAir{Car, Car2, Story, StartT}, notes)` before `Update`;
  cleared (INDEX_NONE) when the director is manual, replaying or not broadcasting.
- New calls (cues 82-107, composed calls, quiet fills, wrap-up) start only when `Clip < 0`.
  Urgent class (CastSpin, CastMoment, CastOffTrack, CastSlowCar, CastRetired, CastRetiredGravel):
  4 s cooldown and the 0.8 s gap after a clip; not the 6 s pass spacing.

## P1 incidents
One pending slot, revalidated each frame, cleared by `ResetSpeech`. Priority: retirement > turned/spin >
major off > slow > minor; cars in P1-P5 first. A waiting top-3 pass goes before an incident, otherwise
the incident first. Windows from the note: spin/moment 5 s, major off 5 s, slow 8 s, minor 3 s, retire 15 s.

| Situation | Cue | Condition |
|---|---|---|
| spin note then turned within 1.5 s | CastSpin | car on air |
| spin note, no turned by +1.5 s | CastMoment | car on air |
| major off | CastOffTrack | car on air |
| minor off | CastOffTrackMinor | car is the shot's main car; >=6 s silence; >=90 s since last minor; none within 20 s of a pass-class call |
| slow | CastSlowCar | on air; not in the pits |
| retired BEACHED | CastRetiredGravel | no on-air need; >=8 s after green |
| retired PIT/OTHER | CastRetired | same |
| end note <=20 s after a spoken incident, >=4 s after that call | CastBackUnderway; if position >= position at incident + 2: CastDownTo + P{n} | on air |

"On air" = OnAir.Car or Car2 is the car at the call frame. Spacing: incident calls >=12 s (back-underway >=4 s);
same car >=45 s except retirements. From green+8 s; nothing at or after Finish.
Incident calls force the callout. Banned words in all bank text (lint in `check_tables`): damage, puncture,
contact, crash, collision, safety car, yellow, flag (except "checkered flag"), mistake, error, engine,
gearbox, failure, penalty, brake. Note: existing lines must be checked too; keep the lint to cues >= 82.

## P2 camera link (audio side only)
- Midfield side-by-side loop tries the on-air pair `{Car, Car2}` first, then the existing order.
- On-air rules of P1. Quiet fills that name a car only name an on-air car (leader gap and fastest-lap recap
  excepted: standings facts).

## P3 composition
`PlaySpeech` takes up to 3 optional parts (`PendingParts`), broadcast only: callout, cue clip, cast slot.
`bForceCallout` ignores the 75 s rule. Missing required part refuses the call (reason 1). Composed captions
merge into one line (English joined with spaces, Japanese directly).
Templates: new P4-P10 pass, callout allowed, slot present, hash%2==0: [callout] CastUpInto P{n} instead of
CastPass; [callout] CastLeadingBy gap; [callout] CastGapChasing gap; [callout] CastDownTo P{n};
[callout] CastBigMover P{n}; wrap-up (P5).
Gap facts: difference of the two cars' line-crossing frames for the same lap / 60; both RACING, same lap;
tenths under 3 s, whole seconds 3-9, never >=9.5 or <0.05; valid 30 s after the second crossing.

## P4 intensity
calm / normal / hot. Kokoro speed: hot 1.10x the cue pace, calm 0.95x; punctuation and wording. Hot also
gets runtime `ClipGain` 1.12 on the voice and the duck target. No voice blending. Hot calls >=20 s apart.
- LeadChangeHot (fallback 5): new leader's lead < 0.6 s or final lap.
- CastPassFrontHot (fallback 35): new position <=3 and (gap to passed < 0.6 s or final lap).
- RaceFinishHot (fallback 37): margin < 0.3 s.
- CastFinalLapHot (fallback 36): P2 < 0.5 s behind.
- CastSpin is always hot. Calm: quiet analysis and wrap-up closing lines.

## P5 quiet time and wrap-up
Quiet scheduler only when cast slots are loaded (else the old `bQuietAnalysis` one-shot). Conditions:
Clip<0, nothing pending, >=20 s since last clip end, >=40 s since last fill, >=30 s after green, before
Finish. First available: (1) on-air battle chase gap, (2) leader gap, (3) laps to go l{n}, n = RaceLaps -
leader lap + 1 in 2..7, once per lap, first 40% of lap, (4) fastest-lap recap (>=120 s apart, >=60 s after
CastFastestLap), (5) big mover (grid gain >=3, >=90 s after green, once), (6) CastQuiet/Wet/Late, max 2.
Wrap-up only if RaceFinish was spoken in this speech session; one-shot flags in `ResetBroadcastHistory`;
>=1.2 s after the previous clip. W1 by Finish+30 s: [winner callout] CastWinner. W2: CastMargin + gap once
P2 crosses, by +40 s. W3: CastSecond + callout, CastThird + callout at their crossings, by +60 s.
W4 by +75 s, one of: margin<0.5 s CastWrapClose; else leader unchanged after green+10 s and winner started
P1 CastWrapLedAll; else grid gain>=3 CastWrapStarted + P{grid}; else no non-minor note for the top 3
CastWrapClean.

## New clips (cues 82-107; CAST = presenter, AN = analyst)
| # | Cue | English / Japanese (second wording after ‖) |
|---|---|---|
|82|CastSpin hot|CAST "And that's a spin!" スピンです！; AN "Round they go. Let's see if they can get going again." 回ってしまいました。再スタートできるでしょうか。‖ CAST "And it's around!" 回った！; AN "That's turned right round. They'll need to get going again." 完全に向きが変わりました。立て直せるでしょうか。|
|83|CastMoment|CAST "Big moment there!" ヒヤリとする場面！; AN "Sideways for a second there. They've held on to it." 一瞬横を向きました。なんとか立て直しています。|
|84|CastOffTrack|CAST "Off the track there!" コースオフ！; AN "That's scrubbed off a lot of speed." かなり速度を落としました。‖ CAST "And they're off!" コースを外れた！; AN "Well off the circuit. Getting back on cleanly is the job now." 大きくはみ出しました。まずは安全にコースへ戻ることです。|
|85|CastOffTrackMinor (CAST)|"Just a little wide there." 少しはらみました。‖ "Runs wide, but keeps it going." ワイドに膨らみましたが、そのまま走っています。‖ "Over the line for a moment there." 一瞬コースをはみ出しました。|
|86|CastSlowCar|CAST "Going very slowly here." かなりゆっくり走っています。; AN "Well below the usual speed through this part of the track." この区間の通常の速度を大きく下回っています。‖ CAST "Very slow now." 今はかなり遅いです。; AN "That's a big loss of time." 大きなタイムロスです。|
|87|CastRetiredGravel (CAST)|"Stuck in the gravel. That's the end of their race." グラベルで止まってしまいました。レースはここまでです。‖ "Beached in the gravel, and out of the race." グラベルにはまり、リタイアです。|
|88|CastRetired (CAST)|"And that's the end of their race." ここでレースを終えます。‖ "Out of the race." リタイアです。|
|89|CastBackUnderway (CAST)|"And they're going again." 再び走り出しました。‖ "Back on the road and going again." コースに戻って走り出しました。|
|90|CastDownTo (CAST)|"Going again, but down to" 再び走り出しましたが、順位は|
|91|CastUpInto (CAST)|"Up into" 浮上して ‖ "That's up to" これで|
|92|CastLeadingBy (CAST)|"Leading by" リードは ‖ "The lead is" トップの差は|
|93|CastGapChasing (CAST)|"Chasing, and the gap is" 追う展開、前との差は ‖ "Gap to the car ahead," 前との差、|
|94|CastBigMover (CAST)|"The big mover so far. Now running" ここまで最も順位を上げています。現在 ‖ "Nobody's gained more since the start. Now running" スタートから最も順位を上げたのはこの車。現在|
|95|CastFastestRecap (CAST)|"Still holds the fastest lap of the race." 依然としてレースのファステストラップを保持しています。‖ "Their lap is still the quickest of the race." ここまでの最速ラップは今もこの車です。|
|96|CastWinner (CAST)|"Takes the win!" 優勝です！ ‖ "Wins the race!" レースを制しました！|
|97|CastMargin (CAST)|"The winning margin," 勝負の差は ‖ "At the line, the gap was" フィニッシュでの差は|
|98|CastSecond (CAST)|"Second place goes to" 2位は ‖ "In second," 2位に入ったのは|
|99|CastThird (CAST)|"And third," そして3位は ‖ "Completing the podium," 表彰台の最後の1台は|
|100|CastWrapLedAll (AN calm)|"Never lost the lead after the start. A controlled run." スタート後は一度もトップを譲りませんでした。落ち着いた走りです。|
|101|CastWrapStarted (CAST)|"The winner started" 優勝者のスタート位置は|
|102|CastWrapClose (AN calm)|"Close all the way to the line. Very little in it at the end." ゴールラインまで接戦でした。最後はほとんど差がありません。|
|103|CastWrapClean (AN calm)|"A clean race for the top three. No trouble for any of them." 上位3台はトラブルなくレースを終えました。|
|104|LeadChangeHot (CAST)|"New leader! What a moment!" トップ交代！ すごい場面です！‖ "And they've taken the lead!" トップを奪いました！|
|105|CastPassFrontHot|CAST "Through, and up the order at the front!" 抜きました！ 上位で順位が動きます！; AN "Still almost nothing between them. This isn't over." まだ差はほとんどありません。勝負は続きます。‖ CAST "Through they go at the front!" 上位で抜きました！; AN "And the car behind is right there to answer." 抜かれた側もすぐ後ろにいます。|
|106|RaceFinishHot (CAST)|"Checkered flag! By the smallest of margins!" チェッカー！ ほんのわずかな差です！‖ "And they've held on at the line! Unbelievable!" ラインまで守り切りました！ 信じられません！|
|107|CastFinalLapHot|CAST "Final lap, and they're nose to tail!" ファイナルラップ、テール・トゥ・ノーズです！; AN "Half a second or less. Anything can happen." 0.5秒もありません。何が起きてもおかしくない。|

Extra calm wordings: cue 30 "Nothing's changed for a while. The next move usually starts with someone losing a
tenth." しばらく動きがありません。次の展開は、誰かが0.1秒失うところから始まります。 / "A calmer phase. Everyone's
found a rhythm through the faster corners." 落ち着いた時間帯です。各車、高速コーナーでリズムをつかんでいます。
Cue 58 "Not long left now. Every tenth counts from here." 残りわずか。ここからは0.1秒が大事です。 / "The closing
laps. Track position is everything now." 終盤です。今は前にいることがすべてです。

Cast slots (`castnum-<id>(-f).wav`, manifest field `cast_slot`, presenter, speed 1.04): p1-p24 "P four."
4位。; t1-t29 under 1 s "point four of a second." 0.4秒。 else "one point two seconds." 1.2秒。; s3-s9
"three seconds." 3秒。; l2-l7 "Three laps to go." 残り3周。 (66 slots x 2).

Count: 112 cue clips + 8 quiet wordings + 132 slots = 252. Bank 1676 -> 1928. CallCount 82 -> 108.

## Phases
0 notes/context/trace and `--broadcast` metrics, 1 renderer tables and gates, 2 composition engine,
3 P1+P2, 4 P4, 5 P5, 6 verification and release. One bounded Opus audit (medium) after phase 6.

## Acceptance
Invariants (every run): I1 each incident call has a note within window for the same car and matching kind;
I2 non-retirement incident calls are on air; I3 new calls never cut a clip, no incident call at/after Finish;
I4 incidents >=12 s (back-underway >=4 s), same car >=45 s, minor >=90 s, hot >=20 s, quiet fills >=40 s;
I5 composed numbers equal logged facts; I6 wrap-up only after RaceFinish, order W1<W2<W3<W4, once each,
matches classification; I7 banned-word lint; I8 radio checks still pass; I9 no director source change,
`run_m4.ps1 -Seed 1812594824` A1-A13 PASS, `-SelfTest` PASS, cut count within 1 of baseline; I10 old bank:
no cue >=82, old quiet rule, no errors; I11 seek past an incident/finish speaks nothing late, pause drops
pending, 2x and cockpit/manual give no broadcast.
Soft targets (standard seed): >=2 incident calls and >=50% of on-air non-minor incidents spoken; speech
<=50%, worst 60 s <=72%, longest silence green-finish <=36 s; on-air match for car-named calls >=60% and not
below baseline; >=4 composed calls from >=2 templates; hot 1..35% of car-named calls; >=2 wrap-up calls;
36-60 calls. Second seed/condition with a retirement and a spin: >=1 retirement call and >=1 spin or moment.

Later (2026-12-17): the "director unchanged" rule (I9) is withdrawn; `docs/screen-match.md` changes the director so
the picture and the words match (on-air share of car-named calls 96%).

## Judgement ledger
Audit (Opus, medium): adopted R1 (CastPassFrontHot needs the 0.6 s gap; "final lap" alone no longer picks it,
because both wordings say the cars are together), R2 (on-air pair only in P3..P16), R3 (a waiting slow-car call
is dropped when the incident ends), R4a (hot takes only when nothing is playing), O3 (big mover judged over all
running cars). Rejected R4b: CastSpin is "always hot" (P4), so the 20 s hot spacing governs the optional hot
takes only; a spin may follow another hot call sooner. Rejected O5 (matches the contract). Open, not fixed:
O1 (a note published between the scan and the audio update at the live edge could be skipped).

## Results (2026-12-16, package of `2e44bd11`, bank 1928)
Invariants (`check_voice_semantics.py --broadcast`): OK on seeds 1812594824, 1, 2, 3 and 42 (42 on the build before
the audit fixes) and with the 1676 bank (no new cue, 32 calls as before). Radio run: invariants and targets 1-5 pass,
same cues as before.

Soft targets met: 37-41 calls; speech 39-44%; worst 60 s at most 68%; longest silence 24-35 s; hot 1 call per race;
2+ wrap-up calls; 2+ incident calls on the standard seed; composed calls on the standard seed 4.
Soft targets NOT met:
- on-air share of car-named calls 21-44% (target >=60%). Not below the old build (17% with the same measure): the
  director is unchanged and pass calls report passes the camera is not showing.
- on-air non-minor incidents spoken about 40% on the standard seed (target >=50%): incidents arriving together are
  limited to one per 12 s.
- only the standard seed had both a retirement and a spin call; seeds 1, 2, 3, 42 had no retirement.

Director regression (`run_m4.ps1 -Seed 1812594824`, idle machine, master `99e6521a` against this branch): digest
identical, NaN 0, p95 13.25 -> 13.09 ms, cuts 83 -> 84, pass coverage identical; `-SelfTest` 0 failed. A2 and A3 of
docs/director-v1.md fail on both builds alike (confirm windows 7/8, swap windows 6/8), so this is not from this change.
