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
CAST, ANALYST, ENG, DRIVER, PIT = "cast", "analyst", "engineer", "driver", "pit_analyst"
VOICE = {
    CAST: ("bm_fable", "en-gb", 1.02),
    ANALYST: ("am_fenrir", "en-us", .97),
    ENG: ("bm_george", "en-gb", 1.02),
    DRIVER: ("am_michael", "en-us", 1.04),
    PIT: ("af_heart", "en-us", .99),
}
FEMALE_VOICE = {
    CAST: ("bf_emma", "en-gb"),
    ANALYST: ("af_heart", "en-us"),
    ENG: ("bf_alice", "en-gb"),
    DRIVER: ("af_sarah", "en-us"),
    PIT: ("af_heart", "en-us"),
}
ROLE_BIT={CAST:1, ENG:1, ANALYST:2, DRIVER:2, PIT:2}
VOICE[PIT]=VOICE[ANALYST]
# Index mirrors FRaceAudio::ECall. Playback and event qualification are untouched.
CUES = [  # role, spoken English, Japanese subtitle
    [(ENG, "Box this lap. Box.", "この周でピットイン。ピットへ。"), (DRIVER, "Yeah, copy. Coming in.", "了解、入るよ。")],
    [(ENG, "That's done. Just watch the exit.", "作業完了。出口に注意して。")],
    [(ENG, "Careful. Stopped car ahead.", "注意。前に止まっている車がいる。")],
    [(DRIVER, "Yeah... I can't keep going.", "ごめん、もう走れない。"), (ENG, "All right. Understood.", "了解した。")],
    [(CAST, "Green flag, and away they go!", "グリーンフラッグ、レーススタート！")],
    [(CAST, "Oh, and we've got a change at the front!", "おっと、トップが入れ替わりました！")],
    [(CAST, "There it is, the checkered flag. That's the win!", "チェッカーフラッグ！ 勝負が決まりました。")],
    [(ENG, "Green, green. Go.", "グリーン、グリーン。行け。")],
    [(ENG, "Car alongside. Just hold your line.", "横に車がいる。そのラインをキープ。")],
    [(ENG, "Clear now.", "もう横にいない。クリア。")],
    [(ENG, "You're in the lane. Mind the limit.", "ピットレーンに入った。速度制限に注意。")],
    [(ENG, "Okay, you're back on track.", "コースに復帰したよ。")],
    [(ENG, "Nice move. Now try and break away.", "いい追い抜きだ。ここから引き離そう。")],
    [(ENG, "They're through. See if you can stay with them.", "抜かれた。離されないようについていこう。")],
    [(ENG, "That's the flag. Bring it back.", "チェッカーだ。そのまま戻ってきて。")],
    [(CAST, "Just five laps. No pit stops today.", "今日は5周、ピットストップはありません。"), (ANALYST, "If you want a place, you've got to make the move out here.", "順位を上げるには、コース上で仕掛けないといけません。")],
    [(CAST, "Eight laps, and one stop between laps three and five.", "8周のレース、3周目から5周目の間に1回ピットインが必要です。"), (ANALYST, "The question is who comes out in clear air.", "復帰した先に交通があるかどうかが鍵ですね。")],
    [(PIT, "The pit window's open for the lead group. The early stops could get them out of traffic.", "先頭集団はピットに入れる周回に入りました。早めに入れば、混戦を抜け出せるかもしれません。")],
    [(CAST, "One of the front runners comes in.", "上位勢の1台がピットに入ります。"), (PIT, "Watch the gap at the exit. That's what tells us if it worked.", "見るべきは出口での差です。そこで作戦の成否が分かります。")],
    [(CAST, "And the move sticks.", "抜き切りました。"), (ANALYST, "The car behind's still there. There might be a move back.", "ただ、後ろはまだ離れていません。抜き返しもありそうです。")],
    [(ANALYST, "Second's right on them now. Look at the exit. That's where the next run starts.", "2位がぴったりついています。立ち上がりに注目です。次の仕掛けはここからです。")],
    [(CAST, "Still side by side in the pack.", "中団はまだ並走しています。"), (ANALYST, "Neither can use the whole track like that. The exit matters here.", "お互いにコース幅を全部は使えません。立ち上がりが勝負です。")],
    [(ANALYST, "The leader's got room now. The closer racing is further back.", "トップは少し余裕ができました。接戦はもう少し後ろです。")],
    [(CAST, "One more lap for the leader.", "トップは残り1周です。"), (ANALYST, "No point taking an extra risk if you don't need the position.", "順位を守れるなら、余計なリスクを取る必要はありません。")],
    [(CAST, "Lead change as the other car stops.", "相手のピットインでトップが入れ替わります。"), (PIT, "On the road, yes. We need the rest of the stops before we know the net order.", "コース上ではそうですね。実質順位は全員が止まってからです。")],
    [(ANALYST, "Look at second. That gap's coming down now. One good exit could bring them right onto the rear wing.", "2位が差を詰めています。立ち上がりが決まれば、すぐ真後ろまで届きそうです。")],
    [(ENG, "You're taking time out of the car ahead. Keep it there.", "前の車との差が縮まっている。その調子。")],
    [(ANALYST, "Back on the road now. Don't read too much into that gap yet. We've still got to compare both stops.", "コースに戻りました。この時点の差は参考です。まだ両方のストップを比べる必要があります。")],
    [(ANALYST, "Now they've both been in. Look at the gap before and after. That's the net result between these two.", "これで両方がピットに入りました。前後の差を見ると、どちらが得をしたか分かります。")],
    [(CAST, "The front row is set at Aoyama. Watch the car starting fifth.", "青山リング、最前列がそろいました。5番グリッドの1台にも注目です。")],
    # 30 CastQuiet (immersion idea 7): analysis for a quiet stretch with nothing else to call.
    [(ANALYST, "Quiet spell at the front. This is where looking after the tyres pays off later.", "先頭はしばらく落ち着いています。ここでタイヤをいたわると、後半に効いてきます。")],
]
BASE_CUES = 31
BASE_CLIPS = 80  # 78 clips for cues 0-29 plus the two takes of cue 30

# Other wordings for the same moment (immersion idea 7). Each variant keeps the roles of its base cue,
# so it has the same cast masks. Files: voice-N-vK.wav and voice-N-vK-mX.wav, manifest "variant": K.
VARIANTS = {
    5: [
        [(CAST, "New leader! That's a big moment in this race.", "新しいトップです！ このレースの大きな場面です。")],
        [(CAST, "And the order at the front has flipped!", "先頭の順位がひっくり返りました！")],
    ],
    18: [
        [(CAST, "Pit lane now for a car from the top five.", "トップ5の1台がピットレーンへ。"),
         (PIT, "A clean stop and a clean release, that's all they need.", "作業とリリースがきれいに決まれば十分です。")],
    ],
    19: [
        [(CAST, "Through, and that's the place.", "抜いて、順位を奪いました。"),
         (ANALYST, "Good commitment on the brakes there.", "ブレーキングでしっかり踏み込みましたね。")],
        [(CAST, "Up the inside, and done.", "インを突いて、決めました。"),
         (ANALYST, "Now they've got to hold it down the next straight.", "次の直線で守り切れるかです。")],
    ],
    20: [
        [(ANALYST, "Second's filling the leader's mirrors now. One mistake and it's gone.", "2位がトップのミラーいっぱいに映っています。ミスひとつで順位が入れ替わります。")],
    ],
    21: [
        [(CAST, "Two cars wheel to wheel in the midfield.", "中団で2台が並んでいます。"),
         (ANALYST, "Whoever gets the better exit comes out ahead.", "立ち上がりがいい方が前に出ます。")],
    ],
    22: [
        [(ANALYST, "That's a comfortable gap at the front now. The fight's further back.", "トップの差には余裕があります。争いはもっと後ろです。")],
    ],
    23: [
        [(CAST, "Last lap for the leader.", "トップ、ファイナルラップに入りました。"),
         (ANALYST, "Just keep it clean from here.", "ここからはミスなくまとめるだけです。")],
    ],
    24: [
        [(CAST, "The leader pits, and there's a new car out front.", "トップがピットに入り、先頭が入れ替わります。"),
         (PIT, "That's only the order on the road. Let the stops play out first.", "今はコース上だけの順位です。全員のピットが終わるまで待ちましょう。")],
    ],
    25: [
        [(ANALYST, "Second's gaining corner by corner. This is getting close.", "2位がコーナーごとに差を詰めています。かなり近づいてきました。")],
    ],
    30: [
        [(ANALYST, "Not much changing for now. Watch the lines through the fast corners, they're all a little different.", "しばらく動きは少なめです。高速コーナーのライン取り、各車少しずつ違いますね。")],
        [(ANALYST, "Everyone's settled into a rhythm. The next chance usually comes when the gaps close up again.", "各車リズムに乗ってきました。次のチャンスは、また差が縮まったときに来ることが多いです。")],
    ],
}

# Car-number callouts (immersion ideas 6 and 7): the presenter names the car before a cue about it.
# Keep in step with ue/Source/RaceSpectator/RaceRoster.h (index = car number - 1). All names are invented.
ROSTER = [
    ("Kisaragi", "キサラギ"), ("Brandvold", "ブランヴォル"), ("Fioravelli", "フィオラヴェリ"), ("Roussande", "ルサンド"),
    ("Feldkamper", "フェルトカンパー"), ("Valderriba", "バルデリバ"), ("Ostervang", "エスターヴァン"), ("Van Doornik", "ファンドールニク"),
    ("Solberget", "ソルベリエット"), ("Kreidlhof", "クライドルホフ"), ("Bergamont", "ベルガモン"), ("Lindqvarn", "リンドクヴァルン"),
    ("Quinteras", "キンテラス"), ("Sagiri", "サギリ"), ("Dorrance", "ドランス"), ("Halmosi", "ハルモシ"),
    ("Valcescu", "ヴァルチェスク"), ("Minasewa", "ミナセワ"), ("Askeby", "アスケビー"), ("Vossberger", "フォスベルガー"),
    ("Duvernelle", "デュヴェルネル"), ("Carranzo", "カランソ"), ("Tammsaluk", "タムサルク"), ("Ocampera", "オカンペラ"),
]
NUMBER_WORDS = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
                "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
                "twenty-one", "twenty-two", "twenty-three", "twenty-four"]
CALLOUT_SPEED = 1.04
# Different intentions have different pacing, not a single uniform narration rate.
PACE = {
    0: (1.10,1.13), 1:(.99,), 2:(1.10,), 3:(.92,.97), 4:(1.08,),
    5:(1.06,), 6:(1.01,), 7:(1.13,), 8:(1.06,), 9:(1.09,), 10:(1.01,),
    11:(1.01,), 12:(1.03,), 13:(.99,), 14:(.97,), 15:(1.03,.94),
    16:(1.01,.94),17:(.99,),18:(1.05,.97),19:(1.07,.99),20:(.95,),
    21:(1.04,.96),22:(.96,),23:(1.02,.97),24:(1.05,.97),25:(.96,),26:(1.02,),27:(.99,),28:(.97,),
}
REPLY_PAUSE = {0:.205, 3:.285, 15:.30, 16:.33, 18:.22, 19:.24, 21:.24, 23:.29, 24:.21}

def filtered(raw: bytes, in_rate: int, role: str) -> np.ndarray:
    radio=role in (ENG,DRIVER)
    filters = ("highpass=f=270,lowpass=f=2650,equalizer=f=830:width_type=q:width=1.05:g=2,acompressor=threshold=0.105:ratio=2.4:attack=8:release=62"
               if radio else "highpass=f=88,lowpass=f=8400,acompressor=threshold=0.16:ratio=1.7:attack=13:release=85")
    if role==DRIVER:
        filters=filters.replace("f=2650","f=2840").replace("f=830","f=710")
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
    # Measured public timing-feed examples use a quiet narrow channel with
    # intermittent ticks, not a full-band noise wash. This is original synthesis.
    band = (1.-np.exp(-(f/620)**3))*np.exp(-(f/(3040 if tail else 2710))**5)
    hiss = np.fft.irfft(np.fft.rfft(white)*band, n)
    t = np.arange(n)/RATE
    u = t/max(duration,1e-6)
    attack=np.minimum(t/(.0027 if tail else .0015),1.)
    stop=np.maximum(0.,np.minimum((duration-t)/(.0035 if tail else .007),1.))
    if tail:
        envelope=attack*stop*(.8*np.exp(-u*2.7)+.19*np.exp(-((u-.61)/.20)**2))
    else:
        envelope=attack*stop*(.65*np.exp(-u*4.7)+.25*np.exp(-((u-.30)/.20)**2))
    # A short, damped switch transient carries the edge through the engine sound.
    click=np.sin(2*np.pi*980*t)*np.exp(-t/.0049)
    click+=.31*np.sin(2*np.pi*1690*t)*np.exp(-t/.0031)
    y=hiss*envelope
    y *= (.089 if tail else .081)/max(np.sqrt(np.mean(y*y)),1e-6)
    return (.46*np.tanh((y+.155*click)/.46)).astype("float32")

def write_wav(path: Path, x: np.ndarray) -> None:
    with wave.open(str(path),"wb") as w:
        w.setparams((1,2,RATE,0,"NONE","not compressed"))
        w.writeframes(np.round(np.clip(x,-.99,.99)*32767).astype("<i2").tobytes())

def clip_count() -> int:
    """Number of WAVs the bank holds: base cues, their variants and two callouts per car."""
    def masks(lines):
        relevant=0
        for role,_,_ in lines:
            relevant|=ROLE_BIT[role]
        return sum(1 for mask in range(4) if not mask & ~relevant)
    n=sum(masks(lines) for lines in CUES)
    assert n==BASE_CLIPS, n
    n+=sum(masks(lines) for vs in VARIANTS.values() for lines in vs)
    return n+2*len(ROSTER)

def gap(seconds: float) -> np.ndarray:
    return np.zeros(round(seconds*RATE),dtype="float32")

EXPECTED_CLIPS = None

def main():
    global EXPECTED_CLIPS
    EXPECTED_CLIPS=clip_count()
    p=argparse.ArgumentParser()
    p.add_argument("--model-dir", required=True, type=Path)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--reuse", type=Path, help="Reuse matching local neural speech takes, never copy reference recordings")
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
    cache={}
    if a.reuse is not None and (a.reuse/"speech-manifest.json").is_file():
        for prior in json.loads((a.reuse/"speech-manifest.json").read_text()):
            f=a.reuse/prior.get("file",f"voice-{prior['cue']}.wav")
            with wave.open(str(f),"rb") as w:
                pcm=np.frombuffer(w.readframes(w.getnframes()),"<i2").astype(np.float32)/32767.
            for prev in prior["lines"]:
                cache[(prev["role"],prev["text"],prev["voice"])]=pcm[prev["start"]:prev["end"]].copy()
    manifest=[]

    def synth(role, text, voice, lang, speed):
        key=(role,text,voice)
        if key not in cache:
            provider.speed=speed
            samples,sr=k.create(text,voice=voice,lang=lang,speed=speed)
            cache[key]=filtered(np.asarray(samples,dtype="<f4").tobytes(),sr,role)
        return cache[key]

    def render(i, lines, variant=0):
        radio=lines[0][0] in (ENG,DRIVER)
        takes={}
        for j,(role,text,ja) in enumerate(lines):
            m,ml,default_speed=VOICE[role]
            f,fl=FEMALE_VOICE[role]
            speed=PACE.get(i,(default_speed,)*len(lines))[j] if j<len(PACE.get(i,())) else default_speed
            for female,(voice,lang) in enumerate(((m,ml),(f,fl))):
                takes[(j,female)]=(synth(role,text,voice,lang,speed),voice)
        relevant=0
        for role,_,_ in lines:
            relevant|=ROLE_BIT[role]
        for mask in range(4):
            if mask & ~relevant:
                continue
            chunks=[]
            records=[]
            n=0
            # Identical switch noises across cast variants of the same event.
            rng=np.random.default_rng(813901+i)
            for j,(role,text,ja) in enumerate(lines):
                if j:
                    chunks.append(gap(REPLY_PAUSE.get(i,.22 if radio else .27)))
                    n+=len(chunks[-1])
                kind=int(bool(mask&ROLE_BIT[role]))
                x,voice=takes[(j,kind)]
                if radio:
                    chunks.extend([squelch(rng,.046+(.007*(i%3)),False),gap(.012)])
                    n+=len(chunks[-2])+len(chunks[-1])
                records.append(dict(role=role,text=text,ja=ja,voice=voice,female=bool(kind),start=n,end=n+len(x)))
                chunks.append(x)
                n+=len(x)
                if radio:
                    chunks.extend([gap(.009),squelch(rng,.062+(.009*((i+j)%3)),True)])
                    n+=len(chunks[-2])+len(chunks[-1])
            x=np.concatenate(chunks)
            assert .6<float(len(x))/RATE<9.8, (i,variant,mask,len(x)/RATE)
            stem=f"voice-{i}" if variant==0 else f"voice-{i}-v{variant}"
            file=f"{stem}.wav" if mask==0 else f"{stem}-m{mask}.wav"
            write_wav(a.out/file,x)
            entry=dict(cue=i,mask=mask,file=file,radio=radio,frames=len(x),rate=RATE,lines=records)
            if variant:
                entry["variant"]=variant
            manifest.append(entry)
            print(f"{i:2}/{variant}/{mask} {len(x)/RATE:.2f}s {', '.join(v['voice'] for v in records)}",flush=True)

    for i, lines in enumerate(CUES):
        render(i, lines)
    assert len(manifest)==BASE_CLIPS
    for i, variants in sorted(VARIANTS.items()):
        base_roles={role for role,_,_ in CUES[i]}
        for v, lines in enumerate(variants, start=1):
            assert {role for role,_,_ in lines}==base_roles, (i, v)
            render(i, lines, v)
    for number,(last,last_ja) in enumerate(ROSTER, start=1):
        text=f"Car {NUMBER_WORDS[number-1]}, {last}."
        ja=f"{number}号車、{last_ja}。"
        for female,(voice,lang) in enumerate(((VOICE[CAST][0],VOICE[CAST][1]),FEMALE_VOICE[CAST])):
            x=synth(CAST,text,voice,lang,CALLOUT_SPEED)
            file=f"callout-{number}.wav" if not female else f"callout-{number}-f.wav"
            write_wav(a.out/file,x)
            manifest.append(dict(callout=number,female=bool(female),file=file,radio=False,frames=len(x),rate=RATE,
                lines=[dict(role=CAST,text=text,ja=ja,voice=voice,female=bool(female),start=0,end=len(x))]))
            print(f"callout {number:2}/{female} {len(x)/RATE:.2f}s {voice}",flush=True)
    assert len(manifest)==EXPECTED_CLIPS, len(manifest)
    (a.out/"speech-manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2),encoding="utf-8")

if __name__=="__main__":
    main()
