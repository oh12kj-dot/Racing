"""Bake Race Spectator's original English dialogue. The game does not load the model.
Build tools: Python 3.10+, kokoro-onnx==0.5.0, FFmpeg.
Use the public Kokoro v1.0 FP32 model and voices-v1.0.bin (see README-speech.md).
"""
from __future__ import annotations
import argparse
import json
import os
from pathlib import Path
import subprocess
import wave

import numpy as np
import onnxruntime as ort
from kokoro_onnx import Kokoro

RATE = 48000
CAST, ANALYST, ENG, DRIVER = "cast", "analyst", "engineer", "driver"
VOICE = {
    CAST: ("bm_fable", "en-gb", 1.01),
    ANALYST: ("af_heart", "en-us", 1.01),
    ENG: ("bf_emma", "en-gb", 1.07),
    DRIVER: ("am_michael", "en-us", 1.10),
}
# Index mirrors FRaceAudio::ECall. A new tuple is a separate person opening the radio.
CUES = [
    [(ENG, "Box this lap. Box, box."), (DRIVER, "Yep. Coming in.")],
    [(ENG, "That's done. Watch the exit.")],
    [(ENG, "Careful. Stopped car ahead.")],
    [(DRIVER, "I can't keep going."), (ENG, "Okay. Understood.")],
    [(CAST, "Green flag! We're racing.")],
    [(CAST, "And that changes the lead!")],
    [(CAST, "There's the checkered flag. The leader takes it!")],
    [(ENG, "Green, green. Let's go.")],
    [(ENG, "Car alongside. Hold your line.")],
    [(ENG, "You're clear now.")],
    [(ENG, "You're in the lane. Keep to the limit.")],
    [(ENG, "You're back on track. Back to race pace.")],
    [(ENG, "Nice move. Let's build a gap.")],
    [(ENG, "They've got through. Stay with them.")],
    [(ENG, "That's the flag. Bring it back.")],
    [(CAST, "Five laps today, with no pit stops."), (ANALYST, "So any positions they gain, they have to earn out here.")],
    [(CAST, "Eight laps, with one stop between laps three and five."), (ANALYST, "Watch who gets clear track after the stop.")],
    [(ANALYST, "The front runners are in the pit window now. A clear lap can be worth more than fighting in traffic.")],
    [(CAST, "One of the front runners is in the pits."), (ANALYST, "The real test is the gap when they rejoin.")],
    [(CAST, "That move sticks!"), (ANALYST, "Now let's see if they can open a gap, or if there's a move back.")],
    [(ANALYST, "Second place is right there. Watch the exit speed. That's what sets up a run on the next straight.")],
    [(CAST, "Two cars side by side in the pack."), (ANALYST, "They've got to leave room, and still get a good exit.")],
    [(ANALYST, "There's a bit of breathing room for the leader now. The action may be further back.")],
    [(CAST, "Final lap for the race leader."), (ANALYST, "No reason to take a risk unless there's a position at stake.")],
    [(CAST, "We've got a new leader while the other car is in the pits."), (ANALYST, "We won't know the real order until the stops cycle through.")],
    [(ANALYST, "Second place is reeling the leader in. If that pace holds, they may get a chance to attack.")],
    [(ENG, "You're gaining on the car ahead. Keep it up.")],
]

def filtered(raw: bytes, in_rate: int, radio: bool) -> np.ndarray:
    filters = ("highpass=f=335,lowpass=f=3040,acompressor=threshold=0.12:ratio=2.3"
               if radio else "highpass=f=100,lowpass=f=8250,acompressor=threshold=0.16:ratio=1.8")
    b = subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ar", str(in_rate), "-ac", "1",
                        "-i", "pipe:0", "-af", filters, "-ar", str(RATE), "-f", "f32le", "pipe:1"],
                       input=raw, capture_output=True, check=True).stdout
    x = np.frombuffer(b, dtype="<f4").copy()
    # Keep quiet phoneme boundaries while dropping auto-added lead/tail silence.
    blocks = np.array_split(x, max(1, len(x)//480))
    active = np.flatnonzero([np.sqrt(np.mean(y*y))>.009 for y in blocks])
    if not len(active):
        raise RuntimeError("Silent TTS output")
    bounds = np.cumsum([0]+[len(y) for y in blocks])
    x = x[max(0,bounds[active[0]]-640):min(len(x),bounds[active[-1]+1]+900)]
    blocks = np.array_split(x, max(1,len(x)//480))
    rms = float(np.percentile([np.sqrt(np.mean(y*y)) for y in blocks], 67))
    x *= min(5., (.26 if radio else .255)/max(.012,rms))
    x = .73*np.tanh(x/.73)
    fade = np.linspace(0,1,240)
    x[:240] *= fade
    x[-240:] *= fade[::-1]
    return x

def squelch(rng: np.random.Generator, duration: float, tail: bool) -> np.ndarray:
    n = round(RATE*duration)
    white = rng.standard_normal(n)
    f = np.fft.rfftfreq(n, 1/RATE)
    band = (1-np.exp(-(f/780)**2))*np.exp(-(f/3600)**4)
    hiss = np.fft.irfft(np.fft.rfft(white)*band, n)
    t = np.linspace(0,1,n)
    # Raise the short, bright squelch itself, not the engineer or driver.
    ripple=1.+.25*np.sin(2*np.pi*(3.5 if tail else 5.)*t+.4)
    envelope=np.minimum(t*23,1.)*(1.-t)**(1.05 if tail else .64)*ripple
    y=hiss*envelope
    y *= (.205 if tail else .197)/max(np.sqrt(np.mean(y*y)),1e-6)
    # Gentle peak control keeps the burst clear without a full-scale click.
    return (.57*np.tanh(y/.57)).astype("float32")

def gap(seconds: float) -> np.ndarray:
    return np.zeros(round(seconds*RATE),dtype="float32")

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--model-dir", required=True, type=Path)
    p.add_argument("--out", required=True, type=Path)
    a=p.parse_args()
    a.out.mkdir(parents=True,exist_ok=True)
    options=ort.SessionOptions()
    options.intra_op_num_threads=min(4,os.cpu_count() or 1)
    options.inter_op_num_threads=1
    sess=ort.InferenceSession(str(a.model_dir/"kokoro-fp32.onnx"),sess_options=options,providers=["CPUExecutionProvider"])
    class RateCompatibleSession:
        # kokoro-onnx 0.5.0 assumes int32 speed for input_ids exports.
        # Read the FP32 graph's actual schema so per-role pace is not truncated.
        def __init__(self, base):
            self.base=base
            self.float_speed=any(i.name=="speed" and i.type=="tensor(float)" for i in base.get_inputs())
        def __getattr__(self, key):
            return getattr(self.base,key)
        def run(self, output_names, inputs):
            if self.float_speed:
                inputs=dict(inputs,speed=np.asarray([self.speed],dtype=np.float32))
            return self.base.run(output_names,inputs)
    provider=RateCompatibleSession(sess)
    k=Kokoro.from_session(provider, str(a.model_dir/"voices.bin"))
    rng=np.random.default_rng(823716)
    manifest=[]
    for i, lines in enumerate(CUES):
        radio=lines[0][0] in (ENG,DRIVER)
        chunks=[]
        records=[]
        n=0
        for j,(role,text) in enumerate(lines):
            if j:
                chunks.append(gap(.17 if radio else .26))
                n+=len(chunks[-1])
            voice,lang,speed=VOICE[role]
            provider.speed=speed
            samples,sr=k.create(text,voice=voice,lang=lang,speed=speed)
            x=filtered(np.asarray(samples,dtype="<f4").tobytes(),sr,radio)
            if radio:
                chunks.extend([squelch(rng,.105+(.007*(i%3)),False),gap(.024)])
                n+=len(chunks[-2])+len(chunks[-1])
            records.append(dict(role=role,text=text,voice=voice,start=n,end=n+len(x)))
            chunks.append(x)
            n+=len(x)
            if radio:
                chunks.extend([gap(.015),squelch(rng,.122+(.012*(j%2)),True)])
                n+=len(chunks[-2])+len(chunks[-1])
        x=np.concatenate(chunks)
        assert .6<float(len(x))/RATE<9.8, (i,len(x)/RATE)
        with wave.open(str(a.out/f"voice-{i}.wav"),"wb") as w:
            w.setparams((1,2,RATE,0,"NONE","not compressed"))
            w.writeframes(np.round(np.clip(x,-.99,.99)*32767).astype("<i2").tobytes())
        manifest.append(dict(cue=i,radio=radio,frames=len(x),rate=RATE,lines=records))
        print(f"{i:2} {len(x)/RATE:.2f}s {', '.join(v['voice'] for v in records)}",flush=True)
    (a.out/"speech-manifest.json").write_text(json.dumps(manifest,indent=2),encoding="utf-8")

if __name__=="__main__":
    main()
