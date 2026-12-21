from collections import defaultdict
from pathlib import Path
import json
p=Path(__file__).resolve().parent
out={}
for s in [4,37,1812594824]:
 out[s]={}
 for ver in ['stock','v7']:
  a=defaultdict(list); tr=p/f'release-{ver}-full-{s}.err'
  if not tr.exists():continue
  for l in tr.open():
   q=l.split()
   if len(q)!=9 or q[0]!='CONTACT':continue
   tick,b,c=map(int,q[1:4]); t=tick/240.-2.
   if t<0:continue
   f=float(q[-1]);k=b,c
   r=a[k]
   if not r or t-r[-1]['end']>2:
    r.append(dict(start=t,end=t,peak=0.,impulse=0.,s=float(q[4]),cars=k))
   y=r[-1];y['end']=t;y['peak']=max(y['peak'],f);y['impulse']+=f/240
  ep=sorted((v for vs in a.values() for v in vs),key=lambda x:x['start'])
  out[s][ver]=dict(completed=tr.with_suffix('.hits').exists(),episodes=len(ep),episode_peak30k=sum(e['peak']>=30000 for e in ep),episode_impulse2500=sum(e['impulse']>=2500 for e in ep),impulse_Ns=round(sum(e['impulse'] for e in ep),2),worst=sorted(ep,key=lambda x:-x['impulse'])[:6])
 print(s,{v:{k:z for k,z in w.items() if k!='worst'} for v,w in out[s].items()})
(p/'release-v7-physical-gate.json').write_text(json.dumps(out,indent=2))


