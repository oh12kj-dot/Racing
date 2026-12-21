import sys
from pathlib import Path
for arm in sys.argv[1:] or ['early']:
 for seed in (1,4,1812594824):
  p=Path(f'{arm}-{seed}.csv')
  if not p.exists(): continue
  b=Path(f'../race-dynamics-review-20261212/inward-{seed}.csv')
  with p.open() as f,b.open() as g:
   n=0
   for n,(x,y) in enumerate(zip(f,g)):
    if not x.endswith('\n'):break
    if x!=y:
     print(arm,seed,n,x.strip(),y.strip()); break
   else:print(arm,seed,'prefix identical',n)
