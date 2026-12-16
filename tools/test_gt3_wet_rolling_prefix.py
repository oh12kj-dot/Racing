"""Tests distinguish physical short prefix from executable trajectory authority."""
import json
import unittest
from pathlib import Path
import numpy as np
from gt3_wet_rolling_prefix import certify,ease

FIXTURE=Path(__file__).parent/'fixtures/gt3_wet_pre_admission_547197.json'

class RollingPrefix(unittest.TestCase):
 def setUp(self):
  self.d=json.loads(FIXTURE.read_text(encoding='utf8'))

 def test_early_follow_is_a_physical_prefix_not_an_ordinary_authorization(self):
  d=self.d['attack_23']
  _,_,v,t,yaw,_,q0,q,L,_,_,react,age,hl,hw=d['values']
  x,ref,k,_,_,r,l,_,g=np.array(d['frames']).T
  for y in (ref+t-ref[0], ref+t-ref[0]+(q-q0)*ease(x/L)):
   result=certify(x,y,k,r,l,g,d['cars'],v,yaw,hl,hw,age,react,1)
   self.assertEqual(result[0],'prefix only')
   self.assertGreater(result[-1],2.29)
   ordinary=certify(x,y,k,r,l,g,d['cars'],v,yaw,hl,hw,age,react,1,ordinary=True)
   self.assertEqual(ordinary[:2],('peer',22))
   self.assertGreater(ordinary[2],.6)
   self.assertLess(ordinary[2],.66)
  lead=[[99,3.,t,v,0.,2.2,1.05,0.]]
  self.assertEqual(certify(x,ref+t-ref[0],k,r,l,g,lead,v,yaw,hl,hw,age,react,.4)[:3], ('peer',99,0.))

 def test_inward_perturbation_does_not_restore_later_peer_clearance(self):
  d=self.d['prefix_controls']['4092']
  _,t,v,q,yaw,hl,hw,react,age,_,_=d['values']
  x,raw,_,_,r,l,k,_,g,_=np.array(d['frames']).T
  for y in (raw+t-raw[0],raw+t-raw[0]-np.sign(q)*ease(x/60)):
   self.assertEqual(certify(x,y,k,r,l,g,d['cars'],v,yaw,hl,hw,age,react,.4)[:2],('peer',22))

if __name__=='__main__':unittest.main()

