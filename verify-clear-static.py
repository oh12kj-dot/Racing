import numpy as np,wave,json,sys
from pathlib import Path
old,new=(Path(x) for x in sys.argv[1:3])
manifest=[json.loads((r/'speech-manifest.json').read_text()) for r in (old,new)]
def read(r,i):
 with wave.open(str(r/f'voice-{i}.wav'),'rb') as w:
  assert w.getnchannels()==1 and w.getsampwidth()==2 and w.getframerate()==48000
  return np.frombuffer(w.readframes(w.getnframes()),'<i2')
def rms(a):return np.sqrt(np.mean((a.astype(float)/32768.)**2))
d=[]; n=0
for a,b in zip(*manifest):
 i=a['cue']
 assert i==b['cue']
 x,y=(read(r,i) for r in (old,new))
 if not b['radio']:
  assert np.array_equal(x,y),(i,"commentary changed")
  continue
 assert np.max(np.abs(y.astype(np.int32)))<30000
 for k,(u,v) in enumerate(zip(a['lines'],b['lines'])):
  assert u['text']==v['text'] and u['voice']==v['voice']
  assert np.array_equal(x[u['start']:u['end']], y[v['start']:v['end']]),(i,u['voice'],"voice samples changed")
  durs=((.071+.012*(i%3),.100+.013*(k%2)),(.105+.007*(i%3),.122+.012*(k%2)))
  for l in range(2):
   vals=[]
   for w,dur,z in ((u,durs[0][l],x),(v,durs[1][l],y)):
    length=round(48000*dur)
    offset=w['start']-1152-length if l==0 else w['end']+720
    vals.append(rms(z[offset:offset+length]))
   assert .10<vals[1]<.25, (i,l,vals)
   d.append(20*np.log10(vals[1]/vals[0]))
  n+=1
print(f'{n} radio utterances: voice PCM unchanged, {len(d)} static bursts tested; old->new RMS min/median gain {min(d):.1f}/{np.median(d):.1f} dB')

