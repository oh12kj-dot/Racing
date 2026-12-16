"""Time-local positive/negative side authority tests; not a return waiver."""
import json
import math
import unittest
from pathlib import Path
import numpy as np

def assess(raw,owner,frames,cars):
 tick,car,s,t,v,q,yaw,hl,hw,react,age,end,target=raw
 x,cy,wr,wl,r,l,k,vlim,lat=frames.T
 error=t-cy[0]
 y=cy+error
 def ext(h,w,angle):
  return h*abs(math.cos(angle))+w*abs(math.sin(angle)),w*abs(math.cos(angle))+h*abs(math.sin(angle))
 h,w=ext(hl,hw,yaw)
 # Existing instantaneous side reserve. Driver diagnostics already include
 # exact room/pair logic; infer the published t_ref from old offset here.
 L0=85.49976597459691
 start=2018.2734967410818
 u=np.clip((s-start)/L0,0,1)
 g=3.6091137839365395*(1-u*u*u*(10+u*(-15+6*u)))
 target_abs=cy[0]-g+target
 # Bounded near-field proof only. With no added lateral move before
 # response, check purely physical noninterpenetration. Ordinary
 # re-entry reserve is independent and is never waived by this check.
 margin=1e9;peer=0
 for dt in np.linspace(0,react+age,25):
  ds=v*dt
  center=float(np.interp(ds,x,y))
  dy=float(np.interp(ds,x,np.gradient(y,x,edge_order=2)))
  angle=math.atan2(dy,1-float(np.interp(ds,x,k))*center)
  hh,ww=ext(hl,hw,angle)
  road=float(np.interp(ds,x,l))-center-ww
  margin=min(margin,road)
  for id,cs,ct,cv,cv_y,cl,cw,cyaw in cars:
   a,b=ext(cl,cw,cyaw)
   lon=abs(cs+(cv-v)*dt)-hh-a-dt*dt
   side=abs(ct+cv_y*dt-center)-ww-b-dt*dt
   m=max(lon,side)
   if m<margin:margin=m;peer=id
 return margin, target_abs, l[0]-w, peer

FIXTURE=Path(__file__).parent/'fixtures/gt3_wet_interim_side_witness.json'
def snapshot(key):
 data=json.loads(FIXTURE.read_text(encoding='utf8'))[str(key)]
 return data['state'],data['owner'],np.array(data['frames']),data['peers']

class InterimAuthority(unittest.TestCase):
 def test_existing_response_guide_is_survivable_with_actual_competing_peer(self):
  margins=[]
  for tick in (4164,4167,4170,4173):
   raw,owner,frames,peers=snapshot(tick)
   self.assertEqual(owner,'Scenario' if tick==4164 else 'SideClearance')
   self.assertTrue(any(c[0]==22 and abs(c[1])<5.25 for c in peers))
   margin,y,edge,binding=assess(raw,owner,frames,peers)
   self.assertEqual(binding,22)
   self.assertLess(y,edge)
   self.assertGreater(margin,.14)
   margins.append(margin)
  self.assertAlmostEqual(margins[0],.174,places=3)

 def test_uncertain_body_overlap_is_not_a_license_to_move_under_side_authority(self):
  raw,owner,frames,peers=snapshot(4164)
  alternative=[]
  for c in peers:
   if c[0]==22:
    c=c.copy();c[1]+=1.;c[2]+=1.2
   alternative.append(c)
  margin,_,_,binding=assess(raw,owner,frames,alternative)
  self.assertEqual(binding,22)
  self.assertLess(margin,0.)

if __name__=='__main__':
 unittest.main()
