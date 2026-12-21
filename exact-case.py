import re,sys
from pathlib import Path
p=Path(__file__).parent
args=sys.argv[1:]
seed=args.pop(0)
i=int(args.pop(0)); j=int(args.pop(0)); x=float(args.pop(0)); y=float(args.pop(0))
for line in (p/f'green-trace-{seed}.err').open():
 if not line.startswith('GREEN '):continue
 h,q=line.split(' peers=',1)
 z=h.split(); tick,ego=int(z[1]),int(z[2]); sec=tick/60-2
 if sec<x or sec>y or ego not in (i,j):continue
 s,t,v=map(float,z[3:6])
 ps=[(int(k),float(ds),float(y),float(u),f=='true')for k,ds,y,u,f in re.findall(r'\((\d+), ([-\d.]+), ([-\d.]+), ([-\d.]+), (true|false)\)',q)]
 relevant=[p for p in ps if p[-1] or p[0] in (i,j) or (p[1]>=0 and abs(p[2]-t)<1.7)]
 print(f'{sec:.2f} {h[6:]} path/flag {relevant}')
