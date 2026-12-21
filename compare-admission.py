import csv,sys
from pathlib import Path
base=Path(__file__).parent
seed,t0,ego,lead=int(sys.argv[1]),float(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4])
for path in [base.parent/'rejoin-asphalt-20261212'/f'release-v7-full-{seed}.csv',base/f'candidate-{seed}.csv']:
 print(path.name)
 with path.open() as f:
  for r in csv.DictReader(f):
   t=float(r['sec'])
   if t>t0+9:break
   if t<t0-1 or round(t*20)%10 or (i:=int(r['car'])) not in [ego,lead]:continue
   print(t,i+1,*[r[k] for k in ['lap','s','t','v','heading','throttle','brake','edge','leadgap']])
