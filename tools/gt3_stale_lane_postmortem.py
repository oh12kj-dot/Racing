"""Offline audit of same-tick native zero return and world path, no actuation."""
import argparse, ast, math, re
from pathlib import Path
import numpy as np

def samples(path):
 for line in Path(path).read_text(encoding='utf8').splitlines():
  if not line.startswith('return7,') or not line.endswith(']'):continue
  t,*a=line.split(',',12)
  if len(a)!=12 or ']],[' not in a[-1]:continue
  tick=int(a[0]); vals=[float(x) for x in a[1:9]]
  clear=a[9]=='true'
  span,route=a[10],a[11]
  if span.startswith('Some('):
   # span has two comma separated floats, separated before the array.
   merged=','.join(a[10:])
   raw,route=merged.split('),[[',1)
   span=ast.literal_eval(raw.removeprefix('Some('))
   route='[['+route
  else:span=None
  f,peers=route.split(']],[')
  yield tick,vals,clear,span,np.array(ast.literal_eval(f+']]')),ast.literal_eval('['+peers)

def check(row,ordinary=True):
 tick,vals,gate,span,fr,peers=row
 s,t,v,age,reaction,hl,hw,horizon=vals
 x,y,k,lo,hi,wl,wr,prof,grip=fr.T
 # Route nominal tangent used only to estimate maximum lateral
 # footprint. Track curve/steering and speed remain the same proposal.
 yaw=np.arctan(np.gradient(y,x,edge_order=2))
 le=hl*abs(np.cos(yaw))+hw*abs(np.sin(yaw))
 we=np.maximum(hw,hl*abs(np.sin(yaw))+hw*abs(np.cos(yaw)))
 stat={'min_paint':math.inf,'min_grip':math.inf,'min_peer':math.inf}
 fail={}
 for n in range(ceil(60*horizon/v)+1):
  dt=n/60
  a=age+dt
  px=min(v*a,horizon)
  yc,kc,l,w,right,left,g=[float(np.interp(px,x,z)) for z in (y,k,le,we,wr,wl,grip)]
  plane=min(yc+right-w,left-yc-w)
  grip_left=g-v*v*abs(kc)
  stat['min_paint']=min(stat['min_paint'],plane)
  stat['min_grip']=min(stat['min_grip'],grip_left)
  if plane<0:fail.setdefault('paint',(dt,px,plane))
  if grip_left<0:fail.setdefault('grip',(dt,px,grip_left))
  for i,ds,cy,cv,ctv,ch,cw,cyaw in peers:
   c1=abs(math.cos(cyaw))*ch+abs(math.sin(cyaw))*cw
   c2=abs(math.cos(cyaw))*cw+abs(math.sin(cyaw))*ch
   du=a*a
   lon=abs(ds+(cv-v)*a)-l-c1-du-(10 if ordinary else 0)
   lat=abs(cy+ctv*a-yc)-w-c2-du-(1 if ordinary else 0)
   z=max(lon,lat)
   stat['min_peer']=min(stat['min_peer'],z)
   if z<0:fail.setdefault('peer',(dt,i,round(lon,5),round(lat,5)))
  if px>=horizon:break
 return {k:round(v,3) for k,v in stat.items()},fail

ceil=math.ceil
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('trace');a=p.parse_args()
 for row in samples(a.trace):
  tick,v,clear,span,fr,o=row
  print(tick,round(v[0],3),clear,'covered',span,'peer4',[(c[0],round(c[1],3),round(c[2],3),round(c[3],3)) for c in o if c[0]==4],check(row))

