"""Rolling witnesses, not a controller. Reused stock pose at each origin, no chaining."""
import argparse
import json, math
from pathlib import Path
import numpy as np
from gt3_wet_rolling_calibration import native_snapshots

# Maxima in the 280 comparative native rows per horizon. They score this
# exact case only and do not prove a general prediction uncertainty model.
GRID=np.array([(0.,1.387,1.227),(.2,1.387,1.227),(.4,2.315,2.633),(.6,4.045,4.643),(1.,8.577,9.768)])

def certify(x,y,k,r,l,grip,cars,v,yaw,hl,hw,age,reaction,horizon,brake=0.,ordinary=False,*,_mixed_clock_test=False):
 d=np.gradient(y,x,edge_order=2)
 a=np.arctan2(d,1-k*y)
 curve=(k+np.gradient(a,x,edge_order=2))/np.hypot(1-k*y,d)
 le=hl*abs(np.cos(a))+hw*abs(np.sin(a))
 w=np.maximum(hl*abs(np.sin(yaw))+hw*abs(np.cos(yaw)),hl*abs(np.sin(a))+hw*abs(np.cos(a)))
 clearance=float('inf')
 for row in range(math.ceil(horizon*60)+1):
  dt=min(row/60,horizon)
  elapsed=max(0.,dt-age-reaction)
  ds=v*(dt+(0. if _mixed_clock_test else age))-.5*brake*elapsed**2; vv=v-brake*elapsed
  cy,ka,ln,wd,rt,lf,g=[np.interp(ds,x,n) for n in (y,curve,le,w,r,l,grip)]
  remaining=min(cy-wd-rt,lf-cy-wd); clearance=min(clearance,remaining)
  if remaining<0:return ('paint',dt,ds,remaining)
  if vv*vv*abs(ka)>g:return ('grip',dt,ds,vv*vv*abs(ka)-g)
  for i,cs,ct,cv,ctv,ch,cw,cyaw in cars:
   a=dt+age
   u_s=max(a*a,np.interp(dt,GRID[:,0],GRID[:,1]))
   u_t=max(a*a,np.interp(dt,GRID[:,0],GRID[:,2]))
   lx=abs(cs+cv*a-ds)-ln-(ch*abs(math.cos(cyaw))+cw*abs(math.sin(cyaw)))-u_s
   ly=abs(ct+ctv*a-cy)-wd-(cw*abs(math.cos(cyaw))+ch*abs(math.sin(cyaw)))-u_t
   if ordinary:lx-=10.;ly-=1.
   if max(lx,ly)<0:return ('peer',i,dt,ds,lx,ly)
 return ('prefix only',horizon,ds,clearance)

def ease(u):
 u=np.clip(u,0.,1.);return u**3*(10+u*(-15+6*u))

def main():
 p=argparse.ArgumentParser();p.add_argument('tube');p.add_argument('fixture');a=p.parse_args()
 witness=json.loads(Path(a.fixture).read_text(encoding='utf8'))['attack_23']
 tick,s,v,t,yaw,opp,q0,q,L,release,R,react,age,hl,hw=witness['values']
 x,ref,k,wl,wr,r,l,_,g=np.array(witness['frames']).T
 print('admission',tick,s)
 for label,y in [('stay_on_lawful_follow',ref+t-ref[0]),('attack_prefix',ref+t-ref[0]+(q-q0)*ease(x/L))]:
  print(label,[(h,certify(x,y,k,r,l,g,witness['cars'],v,yaw,hl,hw,age,react,h,ordinary=False),certify(x,y,k,r,l,g,witness['cars'],v,yaw,hl,hw,age,react,h,ordinary=True)) for h in (.2,.4,.6,1.)])
 snapshots=list(native_snapshots(a.tube))
 for width in (0.,1.):
  print('runtime existing path' if not width else 'geometric inward test, NOT actionable')
  for h in (.4,.6,1.):
   good=[];bad=[]
   for k0,row,fr,cars in snapshots:
    s,t,v,q,yaw,hl,hw,react,age,end,_=row
    x,raw,wr,wl,r,l,k,_,g,_=fr.T
    y=raw+t-raw[0]-width*np.sign(q)*ease(x/60.)
    out=certify(x,y,k,r,l,g,cars,v,yaw,hl,hw,age,react,h)
    (good if out[0]=='prefix only' else bad).append((k0,s,out))
   print(h,'prefix',len(good),'failed',len(bad),'earliest',bad[:2],'latest',bad[-2:])

if __name__=='__main__':main()

