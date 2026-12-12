"""Matched wave admission observed ABI and physics comparison (read-only)."""
from pathlib import Path
from collections import Counter,defaultdict
import csv,json,sys
arg=sys.argv[1:]
for filename in arg:
 p=Path(filename)
 if not p.with_suffix('.log').exists(): print(p,'pending');continue
 rows=list(csv.DictReader(p.open()))
 forces=defaultdict(list)
 obs=[]; defers=[]
 for l in p.with_suffix('.txt').read_text().splitlines():
  a=l.split()
  if not a:continue
  if a[0]=='OWN_FORCE':
   tick,car,peer=map(int,a[1:4]); t=tick/240-2; f=float(a[-1])
   key=car,peer
   if not forces[key] or t-forces[key][-1][1]>2:
    forces[key].append([t,t,f,f/240])
   else:
    r=forces[key][-1]; r[1]=t;r[2]=max(r[2],f);r[3]+=f/240
  if a[0]=='WAVE_DEFER':defers.append(a)
  if a[0]=='WAVE_ADMIT':obs.append(a)
 finish={}
 dnfs={}
 active_off=Counter()
 for x in rows:
  c=int(x['car'])+1; t=float(x['sec']); lap=int(x['lap'])
  if lap>8 and x['run']=='0' and x['lap_time']!='nan':finish.setdefault(c,t)
  if x['run']!='0':dnfs.setdefault(c,t)
  if x['run']=='0' and x['pit']=='0' and lap<=8 and t>=9 and float(x['edge'])<0:active_off[c]+=1
 print(p.name,json.dumps(dict(rows=len(rows),last_t=float(rows[-1]['sec']),observed_admits=len(obs),
  defer_ticks=len(defers),deferred_pairs=Counter(a[2]+'/'+a[3] for a in defers),finish=finish,dnf=dnfs,
  active_center_off=active_off,forces={f'{a}/{b}':v for (a,b),v in forces.items()})))
