from pathlib import Path
import re, sys, wave
import numpy as np
q=Path('build/qa')
def take(name):
 p=q/name/'mix.wav'
 with wave.open(str(p),'rb') as w:
  x=np.frombuffer(w.readframes(w.getnframes()),'<i2').reshape(-1,2).astype(float)/32768
 s=Path(str(p)+'.txt').read_text(encoding='utf-8-sig')
 assert 'radio_samples=0' in s and 'commentary_samples=0' in s
 d={}
 for tick,t,dist in re.findall(r'^mix tick=(\d+) audio_s=([\d.]+) closest=([\d.]+) voices=\d+ cabin=0$',s,re.M):
  t=round(float(t)*48000); y=x[t+4800:t+16800]
  if len(y)<8000:continue
  rms=float(np.sqrt(np.mean(y*y)))
  if rms>.001:d[int(tick)]=(float(dist),rms)
 assert np.max(np.abs(x))<1
 return d
a,b=take(sys.argv[1]),take(sys.argv[2]); groups={'near':[],'transition':[],'mid':[]}
for tick in set(a)&set(b):
 da,xa=a[tick];db,xb=b[tick]
 if abs(da-db)>2 or da>220:continue
 key='near' if da<18 else ('transition' if da<46 else 'mid')
 groups[key].append(20*np.log10(xb/xa))
for key,v in groups.items():
 if v:print(f'{key} ({len(v)} matched windows): median {np.median(v):+.2f}dB, 10–90% {np.percentile(v,[10,90]).round(2)}')
assert len(groups['mid'])>=8 and 1.1<np.median(groups['mid'])<4.5
assert not groups['near'] or abs(np.median(groups['near']))<1.4

