import csv,sys,statistics
from collections import defaultdict
from pathlib import Path
from itertools import groupby
f=Path(sys.argv[1])
per=defaultdict(list); tickdata=defaultdict(list)
for x in csv.DictReader(f.open()):
 try:
  k=int(x['tick']); i=int(x['car'])+1
  if k%12:continue
  t,s,lat,v,yaw,kap,edge=(float(x[n]) for n in ('sec','s','t','v','heading','kappa','edge'))
  if t<40 or int(x['run']) or int(x['pit']):continue
 except (TypeError,ValueError):continue
 z=(t,s,lat,v,yaw,kap,i,int(x['lap']),edge)
 tickdata[t].append(z)
 if 7<v<11.6 and abs(kap)<.004 and edge>1.25: per[i].append(z)
def sign(v):return 1 if v>0 else -1
def summarize(rows):
 if len(rows)<28:return
 signs=[sign(z[4]) for z in rows if abs(z[4])>.12]
 swings=sum(a!=b for a,b in zip(signs,signs[1:]))
 if swings<6:return
 p=rows[min(len(rows)-1,len(rows)*3//4)]
 train=[(round((x[1]-p[1]+2070)%4140-2070,1),x[6],round(x[3]*3.6),round(x[2],1)) for x in tickdata[p[0]] if -125 < (x[1]-p[1]+2070)%4140-2070 < -6 and x[3]<18]
 return (len(rows),f'#{rows[0][6]} lap {rows[0][7]}  {rows[0][0]}?{rows[-1][0]} s {rows[0][1]:.0f}?{rows[-1][1]:.0f} | yaw flips {swings}, median km/h {statistics.median(z[3] for z in rows)*3.6:.1f} | at {p[0]} train {sorted(train,reverse=True)}')
out=[]
for _,rows in per.items():
 g=[]
 for z in rows:
  if g and z[0]-g[-1][0]>.205:
   r=summarize(g)
   if r:out.append(r)
   g=[]
  g.append(z)
 r=summarize(g)
 if r:out.append(r)
for _,x in sorted(out,reverse=True):print(x)
