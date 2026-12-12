from wave_calibrate import *
from wave_calibration_clock import packets,corrected
from wave_calibrate import load as load_world
from functools import partial
from pathlib import Path
archive,truth_view=load_world('wave-cluster-on.txt')
native,delay=load_world('pack-packets.txt')
obs=packets('pack-packets.txt')
fit=train(native,delay,aligned=lambda a,b,k,i:corrected(a,b,obs,k,i))
prevs=train(archive,truth_view)
def compare(a,b):
    A=Path(a).read_text().splitlines();B=Path(b).read_text().splitlines()
    d=lambda ss:{tuple(y.split(',',3)[:3]):y for y in ss[1:]}
    X,Y=d(A),d(B);overlap=X.keys()&Y.keys()
    return sum(X[k]==Y[k] for k in overlap),len(overlap)
print('Exact ABI matched',compare('pack-packets.csv','wave-cluster-on.csv'))
for sec in (654.5,655.,655.5,655.7,655.8,656.):
 k=round((sec+2)*60); i=18
 gt=truth(archive,k,i,[9,13])
 out={}
 for label,w in [('fixed-old-fit',prevs),('same-window-coherent-fit',fit)]:
  group=[]
  for delta in (-1./60,1./60):
   z=corrected(native,delay,obs,k,i,delta)
   if z is None:continue
   p,td=z
   group.extend(predict(p,td,i,w,d,lag) for d in (0,1) for lag in (1,3))
  out[label]={j:([round(o.get(j,[math.inf])[0],2) for o in group],
                    [round(o.get(j,[math.inf]*3)[2],2) for o in group],
                    verdict([o.get(j) for o in group], bool(group))) for j in (9,13)}
 print(round(sec,2),'actual world',gt,'align',obs.get((k,i)),'forecast',out)

for sec in (654.5,655.0,655.8):
 k=round((sec+2)*60)
 found=corrected(native,delay,obs,k,18)
 gt=truth(archive,k,18,[9,13],4.5)
 if found:
  group=[predict(found[0],found[1],18,fit,d,dt,horizon=4.5) for d in (0,1) for dt in (1,3)]
  print('4.5s sensitivity only (no certificate)',sec,gt,
      {j:([round(q.get(j,[math.inf])[0],2) for q in group], verdict([q.get(j) for q in group],True)) for j in (9,13)})
