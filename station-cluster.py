from pathlib import Path
from collections import defaultdict
import csv,math,sys
for p in map(Path,sys.argv[1:]):
 a=defaultdict(list)
 for r in csv.DictReader(p.open()):
  try:t=float(r['sec']);i=int(r['car'])+1;s=float(r['s']);v=float(r['v']);lap=int(r['lap']); off=float(r['edge'])
  except (ValueError,TypeError):continue
  if 'parallel' in p.name:
   if t>=785 and t<=977 and i in [2,8,11,16,17,18,19,21,22,23,24] and lap>=8:a[i].append((t,s,v,off))
  else:
   if 580<=t<=645 and i in [14,20,22] and lap>=5:a[i].append((t,s,v,off))
 print(p.name)
 for m in ([450,600,850,1300,2700,3100,3270,3345,3500] if 'parallel' in p.name else [3040,3125,3190,3270,3345,3460]):
  frames={}
  for i,x in a.items():
   for (t,s,v,_),(tt,ss,vv,__) in zip(x,x[1:]):
    if s<=m<ss and 0<ss-s<15:
     f=(m-s)/(ss-s)
     frames[i]=(t+(tt-t)*f,(v+(vv-v)*f)*3.6);break
  f=sorted([(round(t,2),i,round(v,1)) for i,(t,v) in frames.items()])
  print(m,'first-last spread',round(f[-1][0]-f[0][0],2) if f else '-',f)
