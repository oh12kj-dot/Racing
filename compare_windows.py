import csv,statistics,re
from pathlib import Path
def rd(tag,n,laps):
 p=Path('target',f'{tag}_F-{n}-{laps}.csv')
 if not p.is_file():return
 d=[x for x in csv.DictReader(p.open()) if None not in x.values()]
 return d if len(d)==1080*24 else None
def duration(xs,fn):
 return round(sum(fn(x)for x in xs)/60,3)
def poscars(xs,distance):
 return sum(float(x['s'])>=distance and float(x['s'])<2000 for x in xs[-24:])
def brfirst(d):
 for i in range(24):
  r=d[i::24]
  first=next(j for j,x in enumerate(r) if float(x['applied_th'])>.001)
  end=next(j for j,x in enumerate(r) if float(x['kmh'])>=100)
  vals=[x for x in r[first:end] if float(x['applied_br'])>.1]
  yield ((end+1)/60,vals)
for tag in ['stock','lane','near']:
 together=[]
 for n,k in [(3,5),(1812594824,5),(42,8)]:
  d=rd(tag,n,k)
  if not d:continue
  b=list(brfirst(d))
  t=[x[0]for x in b];together.extend(t)
  print(tag,n,"median/max",round(statistics.median(t),3),round(max(t),3),"pre100",sum(bool(v)for _,v in b),
    "br10",duration(d[:600*24],lambda x:float(x['kmh'])>1 and float(x['applied_br'])>.1),
    "center/body",duration(d,lambda x:float(x['out'])>0),duration(d,lambda x:float(x['bodyout'])>0),
    "body max",round(max(float(x['bodyout'])for x in d),3),"contacts",duration(d,lambda x:float(x['contact'])>0),"peak kN",round(max(float(x['contact'])for x in d)/1000,3),
    "at280/350",poscars(d,280),poscars(d,350))
  for i,(seconds,vv) in enumerate(b):
   if vv:
    x=vv[0];y=int(x['lead'])
    print(" pre100 car",i+1,'first frame',x['frame'],'br',round(float(x['applied_br']),3),'target',x['target_src'],'hard',y+1,'time',round(seconds,3))
 if together:print(tag,'Pooled',len(together),round(statistics.median(together),3),round(max(together),3))
