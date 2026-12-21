from pathlib import Path
from collections import Counter
import json,sys,csv
p=Path(__file__).parent
def event(path):
 with path.open() as f:
  for line in f:
   x=line.strip().split()
   if len(x)>=8 and x[0]=='SPINGUARD': yield(int(x[1])/60-2,int(x[2]),int(x[3]),float(x[4]),float(x[5]),float(x[6]),float(x[7]))
def diff(a,b):
 with a.open('rb') as f,b.open('rb') as g:
  for k,(x,y) in enumerate(zip(f,g)):
   if x!=y:
    if x.endswith(b'\n') and y.endswith(b'\n'):
     return dict(line=k,old=x.decode().strip(),new=y.decode().strip())
    return None
 return None
for name in sys.argv[1:]:
 local=p/f'{name}-37.csv'
 if not local.exists():continue
 base=(p.parent/'race-passing-20261212'/'queueonly-37.csv') if name.startswith('stockspin') else (p.parent/'rejoin-asphalt-20261212'/'align3-37.csv')
 q=diff(base,local)
 all_events=list(event(local.with_suffix('.err')))
 print(json.dumps(dict(mode=name,stop=local.with_suffix('.log').exists(),first_diff=q,first_events=all_events[:3],pairs=Counter((x[1],x[2]) for x in all_events).most_common(),primary_pair=[x for x in all_events if (x[1],x[2])==(6,2)][:10])))

