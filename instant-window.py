import csv,math,json,sys
from pathlib import Path
p=Path(__file__).resolve().parent
root=p.parent
version=sys.argv[1] if len(sys.argv)>1 else 'v1'
v7=root/'rejoin-asphalt-20261212'
files=[v7/'release-v7-full-4.csv',p/f'instant-{version}-4.csv']
base=files[0]
with base.open() as a,files[1].open() as b:
 last=None
 for x,y in zip(a,b):
  if not y.endswith('\n'):break
  if x!=y:
   print('first difference:',y.strip());break
  last=y
 else: print('unchanged through', None if last is None else last.split(',')[1])
for path in files:
 data={i:[] for i in [15,17,19,20,21,24]}
 with path.open() as f:
  for z in csv.DictReader(f):
   if not z['dnf']:continue
   t=float(z['sec']); i=int(z['car'])+1
   if 368<=t<=390 and i in data and int(z['lap'])==4:
    data[i].append(z)
 out={}
 for i,v in data.items():
  if not v:continue
  sec=lambda pred: next((float(z['sec']) for z in v if pred(z)),None)
  speed=lambda z:float(z['v'])*3.6
  box=[z for z in v if 3630<=float(z['s'])<=3850]
  if not box:continue
  out[i]={
   'after374_first_positive_pedal_s':sec(lambda z:float(z['sec'])>=374 and float(z['throttle'])>=.45 and float(z['brake'])<.05),
   'after374_first_75_kmh_s':sec(lambda z:float(z['sec'])>=374 and speed(z)>=75),
   'after374_first_100_kmh_s':sec(lambda z:float(z['sec'])>=374 and speed(z)>=100),
   'low_close_s':round(.05*sum(speed(z)<=75 and 4.3<float(z['leadgap'])<24 for z in box),2),
   'finish_sector_s':sec(lambda z:float(z['s'])>=3850),
  }
 print(path.name,json.dumps(out,indent=1))
