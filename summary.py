import csv,json,statistics as S
from pathlib import Path
from collections import Counter,defaultdict
names='Crest Flare Ridge Mesa Ion'.split()
paths=[Path('assets/vehicles','gt3_'+n.lower()+'.spec.json') for n in names]
specs=[json.loads(p.read_text())for p in paths]
def read(p):
 d=defaultdict(list)
 for r in csv.DictReader(p.open()):
  if None not in r.values():d[int(r['car'])].append(r)
 return d
def threshold(rows,k,y):
 return next((int(x['frame'])/60 for x in rows if float(x[k])>=y),999)
def smry(r):
 times=[threshold(r,'kmh',x)for x in (0.1,20,50,100)]
 start=threshold(r,'applied_th',0.01)
 b=[x for x in r if start<=int(x['frame'])/60<times[3]]
 return (*times,start,max(float(x['applied_br']) for x in b),round(sum(float(x['applied_br'])>.1 for x in b)/60,3),Counter(x['target_src']for x in b if float(x['applied_br'])>.1).most_common(2))
def curve(q,rpm):
 if rpm<=q[0][0]:return q[0][1]
 for (n,t),(m,u) in zip(q,q[1:]):
  if rpm<=m:return t+(u-t)*(rpm-n)/(m-n)
 return q[-1][1]
def print_physical(r,i):
 p=specs[i];d=p['drivetrain'];c=p['engine']
 ratio=d['gear_ratios'][0]*d['final_drive']
 eff=d.get('driveline_efficiency',.92); rad=p['tyre']['rear']['radius']
 peak=max(z[1]for z in c['torque_curve'])
 idle=c['idle_rpm'];idle_torque=curve(c['torque_curve'],idle)
 print('peak / idle N.m',peak,idle_torque,'ratio',ratio,'100% full-coupling geometric denominator N',round(peak*ratio*eff/rad,3))
 for elapsed in (.25,.5,1.0,1.5,2.0):
  x=r[min(len(r)-1,round(elapsed*60)-1)]
  f=lambda k:float(x[k]);rpm=f('rpm');th=f('applied_th');cl=f('applied_cl')
  raw=curve(c['torque_curve'],rpm)
  eng = raw*th-c.get('engine_brake_torque',55.0)*(rpm/c['max_rpm'])*(1-th)
  available=eng*(1-cl)*ratio*eff/rad
  print(elapsed,'gear',x['gear'],'kmh',round(f('kmh'),3),'rpm',round(rpm,2),'cl engagement/TH/br',*[round(a,3)for a in (1-cl,th,f('applied_br'))],'slip/usage',round(f('kappa'),3),round(f('rear_grip_use'),3),'available net driveline N',round(available,2),'forecaster pedal fraction times peak N',round(th*peak*ratio*eff/rad,2),'real Fx / lateral-adjusted friction N',round(f('rear_long_n'),2),round(f('rear_available_n'),2),'pedal-owner',x['th_src'])
for i,n in enumerate(names):
 for wet in ('false','true'):
  p=Path('target',f'audit_straight-{i}-{wet}.csv')
  if p.exists():
   r=read(p)[1]; a=smry(r)
   print('solo',n,wet, 'motion/20/50/100/throttle/peak brake/brake sec/owner',*[round(x,4)for x in a[:-1]],a[-1],'station',r[0]['s'],'idle-ticks through gate',sum(float(x['rpm'])<=specs[i]['engine']['idle_rpm']+1e-6 for x in r))
   if n in ('Mesa','Ridge','Ion'):print_physical(r,i)
for v in ('G','W'):
 collected=defaultdict(list);overall=[]
 for seed,laps in ((3,5),(1812594824,5),(42,8)):
  p=Path('target',f'audit_{v}-{seed}-{laps}.csv')
  if not p.exists():continue
  d=read(p);r=[]
  for i,rows in sorted(d.items()):
   if len(rows)<800:continue
   n=names[[0,1,2,3,4,2][(i-1)%6]]
   x=smry(rows);item=(x[3],x[3]-x[0],n,i,x,seed,rows);r.append(item)
   collected[n].append(item);overall.append(item)
  if r:print(v,seed,'median 0-100',round(S.median(q[0]for q in r),3),'worst three',[(round(q[0],3),q[2],q[3],q[4][5:])for q in sorted(r,reverse=True)[:3]])
 for n,items in collected.items():
  q=max(items)
  print(v,n,len(items),'med/worst',round(S.median(q[0]for q in items),3),round(q[0],3),'most delay from first applied pedal',q[5],q[3], 'begin/first moving/100',q[4][4],q[4][0],q[0])
 if overall:
  for q in sorted(overall,reverse=True)[:3]:
   (_,_,n,i,z,seed,r)=q
   mx_b=max(r[:int(z[3]*60)],key=lambda x:float(x['applied_br']) if float(x['applied_th'])>0 or float(x['kmh'])>1 else -1)
   print(v,'tail',n,seed,i,'br. peak v/target/mode/time',mx_b['kmh'],mx_b['target'],mx_b['driver_mode'],int(mx_b['frame'])/60,mx_b['target_src'])
   first=r[round(z[4]*60)+15]
   print(v,'tail reaction +.25s',n,'RPM/th/cl/br',*[first[k]for k in ('rpm','applied_th','applied_cl','applied_br')],first['th_src'],first['target_src'])
