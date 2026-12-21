from pathlib import Path
import sys
p=Path(__file__).parent
for arm in sys.argv[1:]:
 f=p/f'{arm}-37.err'
 if not f.exists():continue
 last={}
 for l in f.open():
  y=l.split()
  if not y: continue
  if y[0]=='SPINGUARD':
   t=int(y[1])/60.-2
   pair=tuple(y[2:4]); last_t=last.get(pair,-60.)
   if t-last_t>2.: print(arm,f'{t:.3f}','start pair',pair,'s/g/cap/b',*y[4:])
   last[pair]=t
  if y[0]=='FLAG':
   t=int(y[1])/60.-2
   if y[2] not in ('1','5'):continue
   if not (285<=t<=298 or 195<=t<=210):continue
   k=('flag',y[2]); last_t=last.get(k,-60.)
   if t-last_t>1. or abs(t-round(t))<.01: print(arm,f'{t:.3f}',y[0],*y[2:])
   last[k]=t
