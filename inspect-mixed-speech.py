from pathlib import Path
import re,wave,sys
import numpy as np
root=Path('.')
def read(p):
 with wave.open(str(p),'rb') as w:
  x=np.frombuffer(w.readframes(w.getnframes()),'<i2').reshape(-1,w.getnchannels()).astype(float)/32768
  return x.mean(axis=1)
def clip(i):return read(root/'build/race-speech-generated'/f'voice-{i}.wav')
for n in sys.argv[1:]:
 p=root/'build/qa'/n/'mix.wav'
 if not p.exists():continue
 x=read(p)
 for i,t in re.findall(r'^speech kind=(\d+) .*?audio_s=([\d.]+)$',Path(str(p)+'.txt').read_text(encoding='utf-8-sig'),re.M):
  i=int(i); t=round(float(t)*48000); a=clip(i)
  a=a[:min(len(a),len(x)-t)]
  if len(a)<5000:continue
  # Actual generated sample duration plus byte-quantized offset in the trace.
  bu=int(min(len(a),len(x)-t-160))
  a=a[:bu]
  if bu<5000:continue
  b=max(range(-120,121,3),key=lambda off: (np.dot(a[::48],x[t+off:t+off+bu:48]) if t+off>=0 else -1e10))
  y=x[t+b:t+b+bu]
  gain=np.dot(a,y)/max(np.dot(a,a),1e-10)
  resid=y-a*gain
  snr=20*np.log10(max(1e-8,np.std(a*gain)/max(1e-8,np.std(resid))))
  print(f'{n:12} {i:2d} at {t/48000:6.2f}s: voice contribution {gain:.2f}, relative to game bed {snr:+.1f}dB')

