from pathlib import Path
import argparse,array,json,math,wave
p=argparse.ArgumentParser();p.add_argument('path',type=Path);a=p.parse_args()
def rms(xs):return math.sqrt(sum(x*x for x in xs)/max(len(xs),1))
m=json.loads((a.path/'speech-manifest.json').read_text())
assert [x['cue'] for x in m]==list(range(27))
checks=0
for item in m:
 i=item['cue']
 with wave.open(str(a.path/f'voice-{i}.wav'),'rb') as w:
  assert (w.getsampwidth(),w.getnchannels(),w.getframerate(),w.getnframes())==(2,1,48000,item['frames'])
  s=array.array('h',w.readframes(w.getnframes()))
 assert max(map(abs,s))<30000
 for line in item['lines']:
  assert rms(s[line['start']:line['end']])>=850
  if item['radio']:
   start,end=line['start'],line['end']
   front=s[max(0,start-5100):max(0,start-1152)]
   tail=s[end+720:end+4750]
   q=(rms(front),rms(tail))
   assert 140<q[0]<3500 and 140<q[1]<3500,(i,q)
   checks+=1
print(f'27 English cues; {checks} radio utterances with verified onset and tail static; no PCM clipping')

