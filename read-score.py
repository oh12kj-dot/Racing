from pathlib import Path
p=Path(__file__).parent
a=p/'green-score-1812594824.csv'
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
if f.exists():
 for l in f.open():
  if l.startswith('GREEN_SCORE'):
   z=l.split(); t=int(z[1])/60.-2
   print(f'{t:6.2f}',l.strip())
