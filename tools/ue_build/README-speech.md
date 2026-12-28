# Race Spectator English speech

The simulator selects short, original clips from race telemetry. It never sends race state to a server. The voices are synthetic and are not impersonations. Team and driver use independent transmit bursts before and after every turn. Broadcast presenter and analyst stay on a separate dry mix.

## Bake or stage the voice bank

1. Install Python 3.10+, FFmpeg, and `kokoro-onnx==0.5.0` in an isolated Python environment.
2. Download the official [Kokoro ONNX model assets](https://github.com/thewh1teagle/kokoro-onnx/releases/tag/model-files-v1.1): use `kokoro-v1.0.onnx` as `kokoro-fp32.onnx` and `voices-v1.0.bin` as `voices.bin` in a local model folder. The FP32 model works with the Windows ONNX CPU provider. Model/voice weights are for the build machine, not part of the shipped app.
3. Run `python tools/ue_build/render_race_speech.py --model-dir C:/path/to/models --out build/race-speech-generated`. Package normally, or set `RACE_SPEECH_ASSETS` to the full path to the generated WAV and manifest folder. If `RACE_SPEECH_MODEL_DIR` is set, the packaging script can instead render to its own working folder. The game uses the fixed 48 kHz PCM voices and has no Python or inference runtime requirement.
4. Test automatic camera and passenger camera at 1x with their independent K/J switches. Seek should not backfill lines; fast playback and pause should not emit speech.

## Subtitles

The packager ships the generated bilingual manifest alongside the matching WAVs (3000 from the current script; older 1306-, 1200-, 1136-, 166- or 78-clip banks still load). Its sample offsets match each cast variant, including individual radio turns. Enable either language in Settings: when both are on, English appears above smaller Japanese. Captions run even with the sound or voice bus muted. Pause, seek and non-1x playback do not leave an old caption on screen.

Packaging requires a bank: `package_app.ps1` (Shipping; a Development package only warns) and `distribution.py package` refuse to package without one, with a clip count outside the accepted list (78, 166, 1136, 1200, 1306, 1328, 1676, 1928, 1936, 2292, 2780, 3000), with a missing WAV or with a line that lacks either caption. The accepted counts are listed in both scripts (`SPEECH_BANK_SIZES` in `distribution.py`); change them together.

## Trigger scope

- Auto camera: pre-grid preview, start and finish, lead change, entering the pit window, front runners pitting, a recorded clean pass, a visible fight, sustained gain by second place, lead gap, final lap, a featured 8-lap pit rejoin and the net comparison only after both cars pass a shared timing line; format-specific early analysis in 5- and 8-lap races.
- Passenger radio: boxing, pit speed line, service, pit exit, nearby traffic, confirmed pass/gain/loss, clear, approaching a car, a stopped car ahead, retirement, own flag. Car swaps reset the channel. No invented caution flag, damage diagnosis, instructions to change position, or continuously generated spoken embellishment.

## Cast variants and channel sound

For each cue the manifest lists a mask: bit 0 is the presenter/engineer, bit 1 is the analyst/driver. A set bit uses that role's female voice. Unused bits have no duplicate file. A default file is voice-N.wav; a non-default file is voice-N-mX.wav. There are 80 base mono clips across the 31 cues (cue 30 is the quiet-spell analysis line). The engine selects once per race for the broadcast roles and uses the selected car's casting for the radio. Replays retain the same selection.

The switch transients are original synthesis, tuned with envelope and frequency inspection of the public Formula 1 timing-feed radio fragments from Singapore practice on September 15, 2023. Those are examples of genuine team radio, not claims about a particular GT3 team's equipment. Those reference fragments and their speakers are not reproduced in the game. All dialogue is new synthetic speech, not a cloned broadcaster or driver. Pace and turn gaps vary by purpose: brief alerts, slower trouble reports, and more conversational broadcast handoffs.

## Car numbers and other wordings (December 2026)

That step added 86 clips to the 80 base clips:, 38 other wordings of common broadcast cues (voice-N-vK.wav and voice-N-vK-mX.wav, "variant": K in the manifest), and a spoken car-number callout per car in a male and a female presenter voice (callout-N.wav and callout-N-f.wav, "Car fourteen, Nakamura." / 「14号車、ナカムラ。」).

Since 2026-12-15 the callout is two clips played in sequence: a car-number piece (calloutnum-N(-f).wav, "Car fourteen," / 「14号車、」) and a surname piece (calloutsur-P(-f).wav, "Smith." / 「スミス。」). Driver names are the common names of each nation, drawn per race from a 64-surname pool by the race seed (`RaceRoster.h`); P is the pool index drawn for the car, and the script's POOL table must match `RaceRoster.h` in the same order. The pool holds four surnames per nation (balanced 2026-12-16), so the draw favors no nation; new surnames are appended at the end so existing pool indices (and their clips) do not shift. Banks rendered before this change carry a single `callout` entry per car instead; the game skips those entries (no spoken callout, subtitle tag shown) and loads the rest as before.

- The game picks a wording per cue from the frame and the race seed, so a replay hears the same line.
- For a broadcast cue about one car (pass, lead change, pit entry and so on) it plays the callout first, then the cue. Without callout files it shows the car tag in the subtitles instead ("#14 Nakamura | ..." / "14号車 ナカムラ｜...").
- Team radio tags every subtitle line with the car ("#14 Nakamura radio").
- Cue 30 (a quiet spell at the front) is optional: a bank without voice-30.wav simply never plays it.

To rebuild the bank, render into a new, empty folder and point `RACE_SPEECH_ASSETS` at it: the packager skips rendering when its working folder already holds a manifest, so an old 78-clip folder would be shipped unchanged.

```
python tools/ue_build/render_race_speech.py --model-dir C:/path/to/models --out build/race-speech-1213
```

The script checks that it wrote exactly the number of clips `--count` prints.

## Ten variation ideas (December 13, 2026)

`python tools/ue_build/render_race_speech.py --count` prints the bank size (1328 including the opening deck when this section was written; 3000 now); it needs only NumPy. Every new file is optional for the game, which plays an older 1200-, 1136-, 166- or 78-clip bank as before; packaging still needs a complete bank of one of the accepted sizes (see Subtitles). `--reuse <dir>` reuses matching takes from an earlier bank (only the changed callout pieces are synthesized again). See [race-voice-openings.md](../../docs/race-voice-openings.md) for the optional opening overlay.

1. More wordings for team radio (radio cues had one take each). Up to six other takes per cue: `voice-N-vK.wav`.
2. No repeat: each cue skips the take it used last time; replies and joined broadcast takes do the same.
3. Situational lines (cues 31-42 and 58): the flag call follows the result (win, podium, places gained or lost against the grid), a top-three pass, a close final lap or finish, beached in the gravel, wet-race start, grid and quiet lines, and a closing-stages quiet line. A missing clip falls back to the plain cue.
4. New moments (cues 43-54): fastest lap of the race (broadcast and radio), personal best, tyres cold out of the pits and up to temperature, push and save modes, two laps to go, last lap, good or bad start, defend.
5. Joined broadcast pairs: for cues in `COMBINE` the presenter's line from one take can meet the analyst's reply from another.
6. Spoken numbers (cues 55-57 + `num-pN`, `num-gT`, `num-sS`): position once it holds for five seconds, gap ahead or behind at some lap ends. The prefix has no closing squelch; the number piece carries it.
7. Radio crews: each car's crew is `RaceRoster::RadioCrewOf` (car id % 3). Crew 0 keeps the original voices and file names; crews 1 and 2 add `-c1` / `-c2` to every radio file. The gender draw is unchanged.
8. More quiet-spell and pre-race lines: extra takes for cues 29 and 30, plus the wet and late variants above.
9. Driver replies after one-line engineer calls: `reply-N-K(-cS)(-f).wav`, played some of the time.
10. Same sentence at another pace: some wordings are the base words rendered faster or slower (`"speed"` in the manifest).

Memory: the game loads only the masks and crews this race can use, and keeps the clips as 16-bit PCM. `voice_extra ... bytes=` in the voice report shows the total.

## Radio variety (December 16, 2026)

Adds 348 clips (1676 with the 64-surname pool). Cues 55-57 gained five openers each. Cues 67-70 say which way a gap moved since the driver last heard it, ahead of the same number pieces. Cues 71-81 are lap milestones, tyre temperature, lap-time comparisons and brief encouragement. The driver now replies to more calls. Older banks still play: trend cues fall back to cues 56/57 and the other new cues stay silent. Check a full cabin trace with `python tools/ue_build/check_voice_semantics.py --radio cast.txt`.

## Broadcast liveliness (December 16, 2026)

Adds 252 clips (1928). Cues 82-103 cover incidents (off, spin, slow, retired, back underway), sentence openers that the game completes with a number or a name, and the post-race wrap-up. Cues 104-107 are hotter takes of the lead change, front pass, finish and final lap (read about 10% faster and mixed 1.12x). `castnum-<p|t|s|l>N(-f).wav` are the presenter's numbers (manifest field `cast_slot`). Lines for cues 82 on may not claim causes or damage (`BANNED` in `check_tables`). Older banks still play without the new calls. Contract: `docs/broadcast-liveliness.md`. Measure a broadcast trace with `python tools/ue_build/check_voice_semantics.py --broadcast cast.txt`.

## Screen match (December 17, 2026)

Adds 8 clips (1936): cue 108, the on-screen battle line. A car-naming call is spoken only while the director's shot holds those cars (`docs/screen-match.md`).

## Common gaps with real broadcasts (December 17, 2026)

Adds 356 clips (2292). Cues 109-122: contact, yellow flags, the presenter's follow line after a team radio played on the broadcast (push, save, last laps, personal best), questions and answers (battle, is it decided, tyres), the fastest lap time, the pit stop time, and nation, team and grid slot. Cast slots grow to 210: lap minutes, seconds and tenths (`castnum-l…`), 16 nations and 24 team names. The pit reporter now has its own voice (am_eric, female bf_lily). "contact" and "yellow"/"flag" are allowed only in their own cues (`BANNED_ALLOWED`). Older banks still play without the new calls. Contract: `docs/commentary-common-gaps.md`. Render into `C:\AI\tools\kokoro\bank-2292` with `--reuse`; check with `check_voice_semantics.py --self-test` and `--broadcast`.

## Broadcast intonation (December 18, 2026)

The shipped bank has its broadcast lines (presenter, analyst, pit reporter) re-voiced with Chatterbox so calm, building and dramatic calls sound different. Team radio stays Kokoro. Run it on a finished Kokoro bank; file names and the clip count do not change:

```
python tools/ue_build/render_broadcast_intonation.py --bank <kokoro bank> --out <new folder>
```

It needs `chatterbox-tts`, CUDA torch and `transformers` (Whisper) in an isolated environment (on KJPC: `C:\AI\tools\chatterbox\venv`, which also needs `setuptools<81`), and takes about 40 minutes on an RTX 4060 Ti. The male presenter is Chatterbox's default voice; the other roles use the synthetic Kokoro take as their voice reference. Each line is checked by transcript and duration and retried (`--attempts`); failures keep the Kokoro audio and are listed in `intonation-report.json`. Then point `RACE_SPEECH_ASSETS` at the new folder (on KJPC: `C:\AI\tools\chatterbox\bank-2292-cb`, also copied to `build/race-speech-generated`). Chatterbox is MIT licensed and its output carries an inaudible Perth watermark.

## Driver backstories (December 18, 2026)

Adds 488 clips (2780): the lead-in cue `CastBio` (cue 123), 384 presenter stories `bio-<pool>-<kind>(-f).wav` (64 drivers x 3 kinds x 2 voices) and 96 analyst notes `bioa-<kind>-<option>-<wording>(-f).wav`. A backstory is fictional and depends on the driver's pool index alone; `driver_bios.py` (mirrored by `DriverBios.h`) holds the tables and the self-test. Contract: `docs/driver-backstories.md`. Render with `--reuse` into `C:\AI\tools\kokoro\bank-2780`, copy `C:\AI\tools\chatterbox\bank-2292-cb\_takes` into the new Chatterbox output folder first, then run `render_broadcast_intonation.py` (only the new lines are generated).

## Commentary variety (December 21, 2026)

Adds 238 clips (3238): cues 146-160 (the analyst's answer to a gap's trend, storyline payoff, catch projection, predictions,
asides, driver of the day, the pit reporter after a box call, a car yet to stop, a hot closing gap, and the driver asking for
the gap ahead), cast slots 233-238 (`castnum-lc2` ... `lc7`, "about two laps."), more wordings for the busiest calls and ten
more driver replies. Quiet-time topics are now scored and drawn instead of taken in a fixed order, the same fact is not
repeated unchanged, and lines heard in earlier races are avoided (`[RaceSpectator.SpeechHeard]` in GameUserSettings.ini).
Older banks still play. Contract: `docs/commentary/design-contract.md`; steps on KJPC: `docs/commentary/notes.md`.
Render with `--reuse` from the 3000 bank, copy the Chatterbox `_takes` of `bank-3000-cb` into the new output, run
`render_broadcast_intonation.py` (only the new broadcast lines are generated) and `master_broadcast.py`. Count repeats in a
trace with `voice_repeat_report.py`.

## Real team names for the Formula class (December 28, 2026)

The driver introduction names the real team of Formula cars 1 to 22: 11 teams in a male and a female voice, 22 more clips (the bank is 3522). The invented team names stay for GT3, Road and Formula cars 23 and 24. The team order must match `FormulaRoster.h`. A bank without these clips still loads.

## Recorded steward overlay (Stage 5)

Cues 202–206 add 30 clips (3 variants, 2 presenter voices), making the full bank 3552 (3530 without the 22 Formula team names). The new lines use existing surname inserts and Japanese subtitle composition. Older 3500 and 3522 banks remain supported, but steward calls without assets are silent. Use render_race_speech.py --steward-only with local model and voices to generate only the new material; the overlay manifest is intentionally partial and cannot ship alone. Assemble it with the original 3500 bank at approved packaging time, preserving existing clips, and validate the complete manifest. No model download is done by the overlay step. Chatterbox revoicing and transcript checks for these new lines remain a separate validation when local weights are available.
