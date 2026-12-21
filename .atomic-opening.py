import csv,sys
from pathlib import Path
root=Path('target/exp')
for p in sorted(root.glob('atomicBase*.log')):
 t=p.with_name(p.name.replace('Base','Test'))
 if not t.exists() or not t.stat().st_size:continue
 p,t=p.with_suffix('.csv'),t.with_suffix('.csv')
 a,b=[{(int(q['tick'])+120,int(q['car'])):q for q in csv.DictReader(f.open())} for f in (p,t)]
 k=sorted(a.keys()&b.keys())
 diff=[x for x in k if a[x]!=b[x]]
 print(p.name,'n',len(k),'diff',len(diff),'first',diff[:1])
 for key in (diff[:3]+[q for q in ((1067,15),(1068,15),(1070,15),(1151,19),(1148,17)) if q in a and q in b]):
  fields=('s','t','v','th','br','steer','safe','target','lead','restriction','hit')
  print(key,*[tuple(f[key][g] for g in fields) for f in (a,b)])
