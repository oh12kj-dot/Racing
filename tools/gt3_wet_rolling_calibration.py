"""Offline cross-time calibration. Native future poses are scoring only."""
import argparse,ast,csv,math
from pathlib import Path
import numpy as np

def native_snapshots(path):
 for line in Path(path).read_text(encoding='utf8').splitlines():
  if not line.startswith('wet_tube,'):continue
  a=line.split(',',15)
  if a[2]!='23':continue
  f,c=a[15].split('],[',1)
  flags=a[:15];frames=np.array(ast.literal_eval(f+']'));cars=ast.literal_eval('['+c)
  yield int(a[1]),list(map(float,a[3:14])),frames,cars

def report(tube,drive,green):
 samples={(int(q['tick']),int(q['car'])):(float(q['s']),float(q['t'])) for q in csv.DictReader(Path(drive).open(encoding='utf8'))}
 data=list(native_snapshots(tube))
 print('snapshots',len(data), 's',data[0][1][0],data[-1][1][0])
 for h in (12,24,36,60,90,120,180,240):
  errors=[]
  for tick, row, frames,cars in data:
   s,*_,age,_end,_target=row
   for id,ds,t,v,vy,hl,hw,ya in cars:
    if abs(ds)>45:continue
    cross=tick+h-green; lower=cross//12*12
    lo=samples.get((lower,id)); hi=samples.get((lower+12,id))
    if lo is None or hi is None:continue
    f=(cross-lower)/12.
    ns,nt=(a+(b-a)*f for a,b in zip(lo,hi)); ds_time=h/60.
    age_dt=ds_time+age
    errors.append((abs(ns-(s+ds+v*age_dt)), abs(nt-(t+vy*age_dt)),id,tick))
  v=np.array([e[:2] for e in errors])
  print('h',h/60,'n',len(errors),'all p90',np.quantile(v,.9,axis=0).round(3),'all max',v.max(axis=0).round(3),'#22 p90',np.quantile([e[:2] for e in errors if e[2]==22],.9,axis=0).round(3))
  for part,end in [('before_curve',3590),('curve_and_after',0)]:
   group=np.array([e[:2] for e in errors if (e[3]<end if end else e[3]>=3590)])
   if len(group):print(' ',part, len(group),'max',group.max(axis=0).round(3))

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('tube');p.add_argument('drive');p.add_argument('--green-tick',type=int,required=True);a=p.parse_args()
 report(a.tube,a.drive,a.green_tick)

