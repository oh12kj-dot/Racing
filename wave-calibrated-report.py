from wave_calibrate import *
from pathlib import Path
wave,wv=load('wave-cluster-on.txt')
a4,ap=load('wave-cluster-off.txt')
sh,sp=load('../owned-offset-shipped-observer-20261212/shipped-cluster.txt')
pr,pv=load('wave-public-roster.txt')
w=train(wave,wv)
cases=[
 ('critical-pack',pr,pv,wave,655.8,18,(9,13)),
 ('separate A4 pack same sector',a4,ap,a4,659.85,18,(16,)),
 ('deployed pack same sector',sh,sp,sh,652.0,18,(9,)),
 ('wave established pass',wave,wv,wave,638.0,23,(20,)),
 ('A4 established pass',a4,ap,a4,643.65,9,(7,)),
 ('shipped established pass',sh,sp,sh,647.8,10,(13,)),
]
for name,obs,view,answer,t,ego,peers in cases:
 k=round((t+2)*60/3)*3
 f,td=initial(obs,view,k,ego)
 results=[predict(f,td,ego,w,d,lag) for d in (False,True) for lag in (1,3)]
 y=truth(answer,k,ego,peers)
 own=obs[k][ego]
 # Lack of older wide observation coverage is visible to the evaluator
 # independently of what the learned model considered.
 not_retained=[i for i,z in obs[k].items() if i!=ego and i not in f and
                    -110.<=wrapd(z[0]-own[0])<=145.]
 print(name,t,'incomplete roster absent',not_retained,'stock bound',own[-2],'stock brake',own[4])
 for i in peers:
  gap=[r.get(i,[float('inf')]*3)[0] for r in results]
  event=[r.get(i,[float('inf')]*3)[2] for r in results]
  cls=('incomplete' if i not in f else 'disagreement' if any(x<math.inf for x in event) and any(math.isinf(x) for x in event) else 'warning' if all(x<math.inf for x in event) else 'clear')
  if not_retained and cls!='disagreement':cls='incomplete'
  print('#',i,'actual',y.get(i) if y else None,'predicted min',list(np.round(gap,2)),'predicted contact/closing bumper<1m',event,cls)
