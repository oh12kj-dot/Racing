from pathlib import Path
import re,sys
from collections import defaultdict
p=Path(__file__).parent
logs=defaultdict(list)
for line in (p/(sys.argv[1] if len(sys.argv)>1 else 'green-trace-1812594824.err')).open():
 if not line.startswith('GREEN '):continue
 h,q=line.split(' peers=',1)
 z=h.split()
 tick,ego=int(z[1]),int(z[2]); sec=tick/60-2
 if not('Y=false' in h and 'R=false' in h) or sec<20:continue
 s,t,v=map(float,z[3:6]); free=float(re.search(r' free=([\d.]+)',h).group(1))
 if not 6<v<23 or free<v+8:continue
 peer=[(int(i),float(ds),float(y),float(u),f=='true')for i,ds,y,u,f in re.findall(r'\((\d+), ([-\d.]+), ([-\d.]+), ([-\d.]+), (true|false)\)',q)]
 front=sorted((x for x in peer if 4.7<x[1]<24 and abs(x[2]-t)<1.8),key=lambda x:x[1])
 if not front:continue
 i,ds,y,u,f=front[0]
 if f or not 3<u<22 or free-u<8:continue
 if not any(all(k==i or not (-10<d<30 and abs(y2-t-side*2.9)<2.1) for k,d,y2,_,_ in peer) for side in [-1,1]):continue
 if v<u-3:continue
 logs[ego,i].append((sec,s,v,u,ds,h))
final=[]
for key,ls in logs.items():
 seg=[]
 for r in ls:
  if seg and r[0]-seg[-1][0]>.21:
   if len(seg)>=5: final.append((key,seg))
   seg=[]
  seg.append(r)
 if len(seg)>=5:final.append((key,seg))
for k,g in sorted(final,key=lambda x:-len(x[1]))[:20]:
 a=g[len(g)//2]
 print(f'{len(g)*.2:4.1f}s t={a[0]:.2f} s={a[1]:.2f} {k} v={a[2]:.2f} vL={a[3]:.2f} ds={a[4]:.2f} | {a[5]}')

