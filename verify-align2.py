from pathlib import Path
from itertools import zip_longest
p=Path(__file__).parent
for arm in ['align2forces','align2cascade']:
 a=p/f'{arm}-37.csv'; b=p.parent/'rejoin-asphalt-20261212'/'align2-37.csv'
 with a.open('rb') as f,b.open('rb') as g:
  count=0
  for x,y in zip(f,g):
   if x!=y:
    print(arm,'first relative line',count,x.rstrip(),y.rstrip());break
   count+=1
  else: print(arm,'matched to',count)
