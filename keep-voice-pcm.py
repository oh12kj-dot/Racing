from pathlib import Path
import array,json,shutil,sys,wave
old,new=(Path(x) for x in sys.argv[1:3])
p,q=(json.loads((r/'speech-manifest.json').read_text()) for r in (old,new))
def pcm(path):
 with wave.open(str(path),'rb') as w:
  samples=array.array('h'); samples.frombytes(w.readframes(w.getnframes()))
 return samples
for i,(a,b) in enumerate(zip(p,q)):
 assert i==a['cue']==b['cue']
 src,dst=old/f'voice-{i}.wav',new/f'voice-{i}.wav'
 if not b['radio']:
  shutil.copyfile(src,dst); q[i]=a
  continue
 real,new_radio=pcm(src),pcm(dst)
 cursor=0
 out=array.array('h')
 for origin,replacement in zip(a['lines'],b['lines']):
  assert origin['text']==replacement['text'] and origin['voice']==replacement['voice']
  start,end=replacement['start'],replacement['end']
  out.extend(new_radio[cursor:start])
  replacement['start']=len(out)
  out.extend(real[origin['start']:origin['end']])
  replacement['end']=len(out)
  cursor=end
 out.extend(new_radio[cursor:]); b['frames']=len(out)
 with wave.open(str(dst),'wb') as w:
  w.setparams((1,2,48000,0,'NONE','not compressed'));w.writeframes(out.tobytes())
(new/'speech-manifest.json').write_text(json.dumps(q,indent=2))

