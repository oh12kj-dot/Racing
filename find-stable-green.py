from collections import defaultdict
from pathlib import Path
import re,sys,statistics
seed=sys.argv[1]
logs=defaultdict(list)
p=Path(__file__).parent
for line in (p/f'green-trace-{seed}.err').open():
 if not line.startswith('GREEN '):continue
 try: h,q=line.split(' peers=',1)
 except ValueError: continue
 z=h.split(); tick,ego=int(z[1]),int(z[2]); sec=tick/60-2
 if not('Y=false' in h and 'R=false' in h) or sec<20:continue
 s,t,v=map(float,z[3:6]); free=float(re.search(r' free=([\d.]+)',h).group(1))
 cap=float(re.search(r' CAP=[^/]+/([^/]+)/',h).group(1))
 if not 7<v<21 or free<v+9 or not 6<cap<21:continue
 if 3220<s<3600:continue
 pairs=[(int(i),float(ds),float(y),float(u),f=='true')for i,ds,y,u,f in re.findall(r'\((\d+), ([-\d.]+), ([-\d.]+), ([-\d.]+), (true|false)\)',q)]
 front=sorted((r for r in pairs if 8.5<r[1]<28 and abs(r[2]-t)<1.6),key=lambda r:r[1])
 if not front:continue
 i,ds,y,u,f=front[0]
 if f or not 7<u<21 or free-u<9 or cap>u+.7 or v>u+.25 or v<u-2.:continue
 sides=[side for side in (-1,1) if all(k==i or not (-12<d<39 and abs(y2-y-side*2.75)<2.) for k,d,y2,_,_ in pairs)]
 if not sides:continue
 logs[ego,i].append((sec,s,v,u,ds,h,sides))
events=[]
for key,ls in logs.items():
 g=[]
 for r in ls+[None]:
  if r is None or g and r[0]-g[-1][0]>.21:
   if g:events.append((key,g))
   g=[]
   if r is None:break
  g.append(r)
for pair,g in sorted(events,key=lambda x:-len(x[1]))[:22]:
 m=g[len(g)//2]
 print(f'{len(g)*.2:.1f}s ego/lead={pair} @{m[0]:.2f}s speeds {m[2]:.2f}/{m[3]:.2f} gap~{m[4]-4.75:.2f} sides={m[6]} | {m[5]}')
