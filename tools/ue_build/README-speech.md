# Race Spectator English speech

The simulator selects short, original clips from race telemetry. It never sends race state to a server. The voices are synthetic and are not impersonations. Team and driver use independent transmit bursts before and after every turn. Broadcast presenter and analyst stay on a separate dry mix.

## Bake or stage the voice bank

1. Install Python 3.10+, FFmpeg, and `kokoro-onnx==0.5.0` in an isolated Python environment.
2. Download the official [Kokoro ONNX model assets](https://github.com/thewh1teagle/kokoro-onnx/releases/tag/model-files-v1.1): use `kokoro-v1.0.onnx` as `kokoro-fp32.onnx` and `voices-v1.0.bin` as `voices.bin` in a local model folder. The FP32 model works with the Windows ONNX CPU provider. Model/voice weights are for the build machine, not part of the shipped app.
3. Run `python tools/ue_build/render_race_speech.py --model-dir C:/path/to/models --out build/race-speech-generated`. Package normally, or set `RACE_SPEECH_ASSETS` to the full path to the generated WAV and manifest folder. If `RACE_SPEECH_MODEL_DIR` is set, the packaging script can instead render to its own working folder. The game uses the fixed 48 kHz PCM voices and has no Python or inference runtime requirement.
4. Test automatic camera and passenger camera at 1x with their independent K/J switches. Seek should not backfill lines; fast playback and pause should not emit speech.

## Subtitles

The packager ships the generated bilingual manifest alongside the matching 78 WAVs. Its sample offsets match each cast variant, including individual radio turns. Enable either language in Settings: when both are on, English appears above smaller Japanese. Captions run even with the sound or voice bus muted. Pause, seek and non-1x playback do not leave an old caption on screen.

## Trigger scope

- Auto camera: pre-grid preview, start and finish, lead change, entering the pit window, front runners pitting, a recorded clean pass, a visible fight, sustained gain by second place, lead gap, final lap, a featured 8-lap pit rejoin and the net comparison only after both cars pass a shared timing line; format-specific early analysis in 5- and 8-lap races.
- Passenger radio: boxing, pit speed line, service, pit exit, nearby traffic, confirmed pass/gain/loss, clear, approaching a car, a stopped car ahead, retirement, own flag. Car swaps reset the channel. No invented caution flag, damage diagnosis, instructions to change position, or continuously generated spoken embellishment.

## Cast variants and channel sound

For each cue the manifest lists a mask: bit 0 is the presenter/engineer, bit 1 is the analyst/driver. A set bit uses that role's female voice. Unused bits have no duplicate file. A default file is voice-N.wav; a non-default file is voice-N-mX.wav. There are 78 mono clips across the 30 cues. The engine selects once per race for the broadcast roles and uses the selected car's casting for the radio. Replays retain the same selection.

The switch transients are original synthesis, tuned with envelope and frequency inspection of the public Formula 1 timing-feed radio fragments from Singapore practice on September 15, 2023. Those are examples of genuine team radio, not claims about a particular GT3 team's equipment. Those reference fragments and their speakers are not reproduced in the game. All dialogue is new synthetic speech, not a cloned broadcaster or driver. Pace and turn gaps vary by purpose: brief alerts, slower trouble reports, and more conversational broadcast handoffs.
