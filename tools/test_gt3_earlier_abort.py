"""Native earlier held-path witness, frozen and read-only."""
import json
import math
import unittest
from pathlib import Path
import numpy as np

def solve(vals,fr,cars):
 tick,s,v,t,yaw,opp,q0,q1,L,m,R,reaction,age,hl,hw=vals
 x,ref,k,wleft,wright,right,left,limv,grip=fr.T
 def ease(u):
  u=np.clip(u,0,1); return u*u*u*(10+u*(-15+6*u))
 q=q0+(q1-q0)*ease(x/L)
 ret=q+ (q0-q1)*ease((x-L)/R)
 err=t-ref[0]-q0
 paths={'follow':ref+q0+err,'through':ref+q+err,'reserved_abort':ref+ret+err}
 def dims(y):
  d=np.gradient(y,x,edge_order=2)
  yaws=np.arctan2(d,1-k*y)
  curv=(k+np.gradient(yaws,x,edge_order=2))/np.sqrt((1-k*y)**2+d*d)
  return abs(np.cos(yaws))*hl+abs(np.sin(yaws))*hw, abs(np.cos(yaws))*hw+abs(np.sin(yaws))*hl,curv
 def roadway(y,l,w,curv,end):
  mask=x<=end
  return tuple(round(float(a),3) for a in (
   (np.minimum(y-w+wright,wleft-y-w))[mask].min(),
   (np.minimum(y-w-right,left-y-w))[mask].min(),
   (np.minimum(v,limv)**2*np.abs(curv)/grip)[mask].max()))
 def screen(name,a,game_cars):
  y=paths[name]
  l,w,curv=dims(y)
  follow=paths['follow']; l0,w0,_=dims(follow)
  end=m if name!='reserved_abort' else L+R
  for n in range(720):
   dt=n/60
   mov=max(0.,dt-(age+reaction))
   ds=v*(dt+age)+.5*a*mov*mov
   pace=v+a*mov
   if ds>=end or pace<=0:break
   z,L0,W0,Ky,Vlim=[float(np.interp(ds,x,q)) for q in (y,l,w,curv,limv)]
   # The horizon uses the actual committed schedule, not a profile cap
   # assigned to ego instantaneously. Record every unproved brake event.
   if pace**2*abs(Ky) > np.interp(ds,x,grip)+1e-6: return 'grip',round(dt,3),round(ds,3)
   if not np.interp(ds,x,right)+W0<=z<=np.interp(ds,x,left)-W0:
    return 'road',round(dt,3),round(ds,3)
   for i,cs,ct,cv,cy,cl,cw,cyaw in game_cars:
    tau=dt+age
    pp=cs+cv*tau
    pt=ct+cy*tau
    clp=abs(math.cos(cyaw))*cl+abs(math.sin(cyaw))*cw
    cwp=abs(math.cos(cyaw))*cw+abs(math.sin(cyaw))*cl
    d=pp-ds
    gap=abs(d)-L0-clp-tau*tau-10.
    lat=abs(pt-z)-W0-cwp-tau*tau-1.
    if max(gap,lat)>0:continue
    # Same physical prefix for the actual observed slower/faster opponent
    # is legal only while there is real nonoverlap and no worsening.
    old=float(np.interp(ds,x,follow))
    old_lon=abs(d)-float(np.interp(ds,x,l0))-clp-tau*tau-10.
    old_lat=abs(pt-old)-float(np.interp(ds,x,w0))-cwp-tau*tau-1.
    if i==opp and dt<=age+reaction and d>0 and gap+10.>0.30 and max(gap,lat)>=max(old_lon,old_lat)-1e-9:continue
    return ('peer',i,round(dt,3),round(ds,3),round(gap,3),round(lat,3))
  return ('passes shadow only',round(dt,3),round(ds,3))

 return paths,dims,roadway,screen,cars,L+R

class EarlierAbortContract(unittest.TestCase):
 def test_empty_geometry_is_not_enough_to_claim_earlier_abort_schedule(self):
  fixture=Path(__file__).parent/'fixtures/gt3_earlier_abort_witness.json'
  case=json.loads(fixture.read_text())
  paths,dims,roadway,screen,cars,end=solve(case['values'],np.array(case['frames']),case['cars'])
  path=paths['reserved_abort']
  self.assertGreater(roadway(path,*dims(path),end)[0],0.4)
  self.assertEqual(screen('reserved_abort',-4.,[])[0],'passes shadow only')
  for requested_brake in (0.,-4.):
   result=screen('reserved_abort',requested_brake,cars)
   self.assertEqual(result[:2],('peer',17))
   self.assertAlmostEqual(result[2],0.117,places=3)
   self.assertLess(result[-2],-2.)
   self.assertLess(result[-1],-3.)
if __name__=='__main__':
 unittest.main()
