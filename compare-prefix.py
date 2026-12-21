from pathlib import Path
p=Path(__file__).parent
a=p.parent/'eight-queue-20261212/baseline-4.csv'
b=p/'tactile-8-4.csv'
n=d=0; first=last=None
with a.open('rb') as a,b.open('rb') as b:
 next(a);next(b)
 for x,y in zip(a,b):
  if not y.endswith(b'\n'):break
  n+=1
  last=y.split(b',')[1]
  if x!=y:
   d+=1
   if first is None:first=y.decode().strip(),x.decode().strip()
print(n,d,last,first)
