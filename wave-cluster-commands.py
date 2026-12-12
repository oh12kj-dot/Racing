from pathlib import Path
from collections import defaultdict
from bisect import bisect_left
import numpy as np
import json
here=Path('.')
files={
 'wave':here/'wave-cluster-on.txt',
 'A4':here/'wave-cluster-off.txt',
 'shipped':here/'../owned-offset-shipped-observer-20261212/shipped-cluster.txt',
}
frames={};F={}
for mode,f in files.items():
 cars=defaultdict(list); peers=defaultdict(list)
 if not f.exists():continue
 for line in f.open():
  x=line.split()
  if len(x)<10:continue
  if x[0]=='CLUSTER_CAR':
   tick,c=map(int,x[1:3]);s,t,sv,yaw=map(float,x[3:7])
   kv={z.split('=',1)[0]:z.split('=',1)[1]for z in x[7:] if '=' in z}
   kv.update(tick=tick,c=c,s=s,t=t,v=sv,yaw=yaw,sec=tick/60-2)
   cars[c].append(kv)
  elif x[0]=='CLUSTER_PEER':
   tick,c,other=map(int,x[1:4]); kv={n.split('=',1)[0]:float(n.split('=',1)[1])for n in x[4:] if '=' in n}
   peers[tick,c].append((other,kv))
 frames[mode]=cars;F[mode]=peers
spec={
 'first_corner':(8,584.15,589.65,586.5,592.2,590.2,596.5),
 'first_front':(9,654.0,658.52,646.8,651.2,638.7,643.6),
 'first_rear':(18,653.0,658.52,649.8,656.2,657.0,663.0),
}
def fmt(z):
 return (round(z['sec'],2),z['s'],z['t'],z['v'],z['yaw'],z['mode'],z['owner'],z['t_req'],z['v_req'],z['safe'],z['a'],z['steer'],z['brake'],z['throttle'],z['lead'],z['rejoin'])
for n,x in spec.items():
 c,wa,wb,sa,sb,aa,ab=x
 if not all(k in frames and frames[k].get(c) and frames[k][c][-1]['sec']>=hi for k,hi in [('wave',wb),('shipped',sb),('A4',ab)]):
  print(n,'pending')
  continue
 active=[z for z in frames['wave'][c]if wa<=z['sec']<=wb]
 acts={}
 for arm,lo,hi in [('shipped',sa,sb),('A4',aa,ab)]:
  acts[arm]=[z for z in frames[arm][c] if lo<=z['sec']<=hi]
 print(n,c,'fields sec s t vs yaw mode owner t_req v_req safe a steer brake throttle lead rejoin')
 for i,z in enumerate(active):
  if i%10 and i!=len(active)-1:continue
  print('wave',fmt(z),'peers',[(id,round(w['ds'],2),round(w['t'],2),round(w['sd'],2),round(w['brake'],2))for id,w in F['wave'][z['tick'],c]])
  for arm,rs in acts.items():
   if rs:
    e=min(rs,key=lambda a:abs(a['s']-z['s']))
    print(arm,fmt(e),'peers',[(id,round(w['ds'],2),round(w['t'],2),round(w['sd'],2),round(w['brake'],2))for id,w in F[arm][e['tick'],c]])
