from pathlib import Path
import re,sys
p=Path(__file__).parent
a=p/'green-trace-1812594824.csv'
b=p.parent/'rejoin-asphalt-20261212'/'release-v7-full-1812594824.csv'
n=0
if a.exists():
 for x,y in zip(a.open('rb'),b.open('rb')):
  if not (x.endswith(b'\n') and y.endswith(b'\n')):break
  if x!=y:
   print('First difference',n,x.decode().strip(),y.decode().strip());break
  n+=1
 print('Matched rows',n)
f=a.with_suffix('.err')
if not f.exists():sys.exit(0)
bands=[(100,107,(15,17)),(279,287,(4,5,3,6)),(379,387,(7,10))]
for x in f.open(encoding='utf8'):
 if not x.startswith('GREEN '):continue
 z=x.split(maxsplit=6)
 tick,car=int(z[1]),int(z[2]); t=tick/60-2.
 if any(lo<=t<=hi and car in ids for lo,hi,ids in bands):
  print(f'{t:6.2f}',x.strip())
