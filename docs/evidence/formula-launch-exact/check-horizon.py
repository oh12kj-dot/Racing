"""Offline paired local evidence; no simulation or codepath change."""
import csv
from itertools import product
from pathlib import Path
p=Path(__file__).with_name('check-swept.py')
exec(p.read_text().split("for j in (462")[0])
rows={}
for case in ('stock','bite'):
 with Path(f'target/{case}_F-42-8.csv').open() as stream:
  rows[case]={(int(r['frame']),int(r['car'])):r for r in csv.DictReader(stream) if int(r['car']) in (22,24)}
def v(case,j,i,k='kmh'): return float(rows[case][j,i][k])
def approx(j,i):
 return ((v('stock',j,i,'s'),v('stock',j,i,'t')),
         (math.cos(v('stock',j,i,'heading')), math.sin(v('stock',j,i,'heading'))),
         scaled(tuple(v('stock',j,i,k)-v('stock',j-6,i,k) for k in ('s','t')),10))
def first_acc(case,i,threshold):
 return next(j for j in range(445,511) if all((v(case,q+1,i)-v(case,q,i))*60/3.6<-threshold for q in range(j,j+6)))
def modified(a,f,n,ds,dt,vs,vt):
 return (add(a[0],add(scaled(f,ds),scaled(n,dt))),a[1],add(a[2],add(scaled(f,vs),scaled(n,vt))))
def result(a,b,h): return sweep(a,b,h)[0]
limits=(.15,.10,.35,.15)
for h in (.50,.65,.70,.75,.80,.85,.90):
 flags={k:[] for k in ('nominal','robust','stock_approx','parallel')}
 for j in range(455,512):
  a,b=poses[j,22],poses[j,24]
  f,n=axes(b)
  t=result(a,b,h)
  variations=[result(modified(a,f,n,*[s*z for s,z in zip(signs,limits)]),b,h) for signs in product((-1,1),repeat=4)]
  if t is not None: flags['nominal'].append(j)
  if t is not None and all(t is not None for t in variations): flags['robust'].append(j)
  if result(approx(j,22),approx(j,24),h) is not None: flags['stock_approx'].append(j)
  ds=dot(sub(a[0],b[0]),f);close=max(0.,dot(sub(b[2],a[2]),f))
  for side,speed,offset in product((-1.,1.),(0.,close),(2.25,4.18)):
   pa=(add(b[0],add(scaled(f,ds),scaled(n,side*offset))),b[1],sub(b[2],scaled(f,speed)))
   pv=[result(modified(pa,f,n,*[s*z for s,z in zip(signs,limits)]),b,h) for signs in product((-1,1),repeat=4)]
   if any(t is not None for t in pv):flags['parallel'].append(j)
 # At least two consecutive positive observations and timestamp seen 10 frames late.
 def first(group):
  j=next((j for j,k in zip(group,group[1:]) if k==j+1),None)
  return None if j is None else (j,j+11,(522-j-11)/60)
 print(h, {k:(first(g),len(g)) for k,g in flags.items()})
for c in ('stock','bite'):
 for i in (22,24):
  jf=[first_acc(c,i,k) for k in (2,5,10)]
  jbr=next(j for j in range(445,507) if all(v(c,q,i,'applied_br')>=.20 for q in range(j,j+6)))
  jpeak=max(range(475,522),key=lambda j:(v(c,j-6,i)-v(c,j,i))/3.6*10)
  print(c,i,'br>=.2',jbr,'first sustained decel',jf,'peak 100ms',(v(c,jpeak-6,i)-v(c,jpeak,i))/3.6*10,jpeak)


