# Context-aware race openings

The 1200-file bank adds 64 optional clips: eight cue groups, two original
scripts each, four established presenter/analyst voice pairings per script. The presenter gives a short event pickup; the analyst adds a differently paced explanation after a natural pause. English display spellings and synth phonetics are decoupled. Seven groups are
the supported five/eight-lap GT3 clear and light-rain formats, dry five/eight
lap Formula, and dry five lap Road Sport. The eighth is an earned launch
observation. A fixed first sector position is never invented: the chosen
car must actually have gained at least two grid positions and held its new
position for two seconds on the same lap as the leader. There is one such
story per opening stretch and it does not replace safety or pass calls.

On each new race with an eligible deck, the green flag speaks class, weather,
and appropriate lap/pit facts in one natural opening instead of an extra
pre-start template and a later boilerplate format reminder. The last accepted
wording is stored per context under [RaceSpectator.SpeechOpenings] in the user's
standard GameUserSettings.ini. Two takes alternate even when the physics seed,
settings and broadcast voice are identical. A seek/replay in the same session
uses the cached take and never consumes another. Old or incomplete banks keep
both existing pre-start and green/format calls. There is no change to load
completion gates, car physics, cue IDs 0–58, or the established voice/caption
settings.

To make an incremental local overlay against the complete current bank:

```
python tools/ue_build/render_race_speech.py --model-dir PATH_TO_MODELS --reuse PATH_TO_1136_BANK --out PATH_TO_OVERLAY --opening-overlay --threads 2
```

Copy those WAVs and the merged manifest **onto a full copy of the previous
bank**. The overlay alone is not a package. No reference audio is redistributed;
the new WAVs are original English Kokoro presenter synthesis with corresponding
Japanese subtitles. Keep the shipped settings directory intact across updates.

Native regression: `tools/ue_build/test_race_openings.ps1 -Package PATH_TO_WIN64_PACKAGE -Out PATH_TO_NEW_TEST_DIR -Replay -AllContexts`.
It launches three identical-seed dry GT3 races from one isolated settings
profile, then verifies other weather/classes under a second seed; a replay
probe requires the in-race take not to advance. Output contains exact cues
and takes. The initial start still occurs before any short, evidence-driven
opening movement analysis.


## Speech direction and evidence

The original [SRO English broadcast](https://www.youtube.com/watch?v=fBMyyNTz1S0)
was inspected around 24:48–25:01 (original automatic captions and a local
decoded excerpt). The [official F1 highlights](https://www.youtube.com/watch?v=daWr9xnkKS4)
were inspected at 0:04–0:28 using local decoding and machine transcription,
with the start call near 0:14. [David Croft’s interview](https://www.autosport.com/f1/news/my-job-in-f1-sky-f1-lead-commentator-david-croft-4981568/4981568/)
describes the presenter’s role in helping experts react to the unfolding race.
The useful design distinction was the quick live pickup followed by calmer
context, not any particular broadcaster's voice or catchphrase. No reference
audio is shipped. There was no direct human listening check in this session.

Local English ASR recognized GT3 in both rendered starts and M2 and 718 in the
Road Sport sample. The old/new comparison is level-matched and shortens the
old pause between the green call and the separate format line for audition.
That comparison is for speech delivery, not an exact recording of race
playback timing.

