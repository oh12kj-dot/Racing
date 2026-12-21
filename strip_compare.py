
from pathlib import Path
import csv,statistics as S,collections,math,sys
tag_trial='strip'
style=lambda i:[0,1,2,3,4,2][(i-1)%6]
names='Crest Flare Ridge Mesa Ion'.split()
radii=[.355,.355,.355,.355,.355]
def read(path):
 d=collections.defaultdict(list)
 for x in csv.DictReader(path.open()):
  if None not in x.values():d[int(x['car'])].append(x)
 return d
def summary(seq):
 f=lambda obj,k:float(obj[k]); th=lambda v:next(int(x['frame']) for x in seq if f(x,'kmh')>=v)
 start=next(int(x['frame']) for x in seq if f(x,'applied_th')>=.01)
 thresholds=[th(v)for v in (.1,20,50,100)]
 r=seq[start-1:thresholds[1]]; all=seq
 def maxv(k):
  return max(f(x,k)for x in r)
 def ds(x):
  # split_audit.spin is wheel surface speed, already radiused.
  v=f(x,'kmh')/3.6
  return max(0.,(f(x,'spin')-v)/max(abs(v),2.5))
 return dict(begin=start/60,motion=thresholds[0]/60,k20=thresholds[1]/60,k50=thresholds[2]/60,k100=thresholds[3]/60,
  slip=maxv('kappa'),over=max(map(ds,r)),usage=maxv('rear_grip_use'),br20=maxv('applied_br'),
  br100=sum(f(x,'applied_br')>.10 for x in seq[start-1:thresholds[3]-1])/60,
  hits=sum(f(x,'contact')>0 for x in all),peak=max(f(x,'contact')for x in all),impulse=sum(f(x,'contact')for x in all)/60,
  centre=sum(f(x,'out')>0 for x in all)/60, body=sum(f(x,'bodyout')>0 for x in all)/60, edgemax=max(f(x,'bodyout')for x in all))
def view(a):
 return tuple(round(a[k],4)for k in ('begin','motion','k20','k50','k100','slip','over','usage','br20'))
for i,n in enumerate(names):
 for surface in ('false','true'):
  pa=Path('target',f'audit_straight-{i}-{surface}.csv')
  pb=Path('target',f'{tag_trial}_straight-{i}-{surface}.csv')
  if pa.exists()and pb.exists() and pb.stat().st_size:
   a,b=read(pa)[1],read(pb)[1]
   print(n,surface,view(summary(a)),view(summary(b)))
   delta=next(((i,a1,b1)for i,(a1,b1) in enumerate(zip(a,b))if a1!=b1),None)
   if delta:
    i,a,b=delta;print(' first changed tick',i+1,'speed',a['kmh'],b['kmh'],'throttle',a['applied_th'],b['applied_th'],'clutch',a['applied_cl'],b['applied_cl'])
for cls in ('W',):
 for n,l in [(3,5)]:
  files=[Path('../gt3-launch-causes-1216/target',f'audit_{cls}-{n}-{l}.csv'), Path('target',f'strip_{cls}-{n}-{l}.csv')]
  trials=[read(p) if p.is_file() else {} for p in files]
  if any(len(d)!=24 or min(len(x)for x in d.values())!=900 for d in trials):continue
  print(cls,n)
  for d in trials:
   e={i:summary(x)for i,x in d.items()}
   mm=lambda k,reducer=max:round(reducer(a[k]for a in e.values()),4)
   slow=max(e,key=lambda i:e[i]['k100'])
   print('begin/motion med',mm('begin',S.median),mm('motion',S.median),'20/100 med',mm('k20',S.median),mm('k100',S.median), 'max',mm('k20'),mm('k100'),names[style(slow)],slow,
    'slip/over/usage',mm('slip'),mm('over'),mm('usage'),'br>10',sum(x['br100']>0 for x in e.values()),mm('br100',sum),'contacts',mm('hits',sum),mm('peak'),mm('impulse',sum),
    'edge',mm('centre',sum),mm('body',sum),mm('edgemax'))
  a,b=trials
  for state in ('clear','occupied','uncertain'):
   print(state,{i:sum(y['launch_clear']==state for y in seq) for i,seq in b.items() if any(y['launch_clear']==state for y in seq)})
  for i in b:
   bi=[y for y in b[i] if float(y['vehicle_th']) > float(y['applied_th'])+1e-7]
   if bi:
    print('actual beneficiary',i,names[style(i)],len(bi),
      'time20',summary(a[i])['k20'],summary(b[i])['k20'],'100',summary(a[i])['k100'],summary(b[i])['k100'])
  print('Ridge #24 trace',view(summary(a[24])),view(summary(b[24])))
  accepted=[(i,y)for i in b for y in b[i] if float(y['vehicle_th']) > float(y['applied_th'])+1e-7]
  print('physical boost logged on last 240Hz step',len(accepted),'cars',len(set(i for i,y in accepted)),'max',max((float(y['vehicle_th'])-float(y['applied_th']) for _,y in accepted),default=0.0),
        'sim-clock span',min((int(y['frame']) for _,y in accepted),default=0)/60,max((int(y['frame']) for _,y in accepted),default=0)/60,
        'braking simultaneously',sum(float(y['vehicle_br'])>0 for _,y in accepted))
  for mark in ('applied_th','applied_br','applied_cl','kmh'):
   diffs=[(int(x['frame']),i,x[mark],y[mark]) for i in a for x,y in zip(a[i],b[i])if abs(float(x[mark])-float(y[mark]))>0.1]
   print('first changed >.1',mark,min(diffs)if diffs else '-')
