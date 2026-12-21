from pathlib import Path
from collections import Counter
from statistics import median
import argparse,csv,json,math
p=argparse.ArgumentParser()
p.add_argument('directory',type=Path)
p.add_argument('seed',type=int)
p.add_argument('cars',type=int,nargs='+')
o=p.parse_args()
def load(tag):
 d={}
 for r in csv.DictReader((o.directory/f'{tag}-R5-{o.seed}.csv').open()):
  d.setdefault(int(r['car']),[]).append(r)
 return d
reg=load('launchGrid'); result=[]
for cid in o.cars:
 sol=load(f'launchSolo{cid}')
 both={}
 for key,v in [('grid',reg[cid]),('cleared',sol[cid])]:
  def t(i):return int(i['tick'])/60
  def up(target):
   for a,b in zip(v,v[1:]):
    if float(a['v'])<target<=float(b['v']): return round(t(a)+(t(b)-t(a))*(target-float(a['v']))/(float(b['v'])-float(a['v'])),4)
  hit=up(100) or 22.0
  rez={'t':{x:up(x) for x in (.1,2,20,50,80,100)},'green_release':next((t(a) for a in v if a['restriction']!='Unavailable' and float(a['brake_actual'])<.2),None),'headway_lt_2m_s':sum(t(x)<=hit and float(x['closer_front_m'])<2 for x in v)/60,'first_rpm':float(v[0]['rpm']),'windows':[]}
  for lo,hi in zip([0,1,2,3,4,5,6,8,10,12,14],[1,2,3,4,5,6,8,10,12,14,22]):
   rows=[r for r in v if lo<=t(r)<min(hit,hi)]
   if not rows:continue
   med=lambda n:round(median(float(r[n]) for r in rows),2)
   a,b=rows[0],rows[-1]
   rez['windows'].append({'seconds':[lo,hi],'start/end_kmh':[float(a['v']),float(b['v'])],'accel_mps2':round((float(b['v'])-float(a['v']))/3.6/max(.0167,t(b)-t(a)),2),'rpm':med('rpm'),'gear':dict(Counter(r['gear_actual']for r in rows)),'clutch':med('clutch_actual'),'th':med('throttle_actual'),'br':med('brake_actual'),'long_force_N':med('driven_force_n'),'grip_usage':med('grip_max'),'engine_curve_Nm':med('engine_curve_nm'),'native_target':med('target'),'hard_min':min(float(r['safe'])for r in rows),'restriction':dict(Counter(r['restriction']for r in rows)),'th_source':dict(Counter(r['thSource']for r in rows)),'front':dict(Counter(r['closer_front_id'] for r in rows))})
  both[key]=rez
  print(cid,key,rez['t'],'release',rez['green_release'],'close',rez['headway_lt_2m_s'])
  for r in rez['windows']:print(r)
 result.append({'slot':cid,**both})
(o.directory/f'launch-audit-{o.seed}.json').write_text(json.dumps(result,indent=2))
