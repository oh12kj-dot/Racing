import json,math
import unittest
from pathlib import Path
import numpy as np
from gt3_first_zero_admission_shadow import painted_abreast_horizon,sweep

class FirstZero(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
    cls.rows=json.loads((Path(__file__).parent/'fixtures/gt3_first_zero_admission.json').read_text(encoding='utf8'))
 def read(self,key):
    v,r,p=(np.asarray(q) for q in self.rows[key])
    return v,r,p,v[5]+v[6],(v[10]+v[11])/v[4]-math.ceil(v[6]*60.)/60.

 def test_observed_abreast_prefix_and_unchanged_inherited_fallback_is_not_terminally_clear(self):
    v,r,p,prefix,terminal=self.read('42/834/2')
    a=sweep(v,r,p,prefix,0); b=sweep(v,r,p,prefix,2)
    self.assertGreater(min(a[:5]),0)
    self.assertGreater(min(b[:5]),0)
    self.assertGreater(a[-1],.62)
    self.assertAlmostEqual(a[-1],b[-1])
    a=sweep(v,r,p,terminal,0); b=sweep(v,r,p,terminal,2)
    self.assertGreater(b[-1]-a[-1],.25)
    self.assertEqual((a[5],b[5]),(1,1))
    self.assertLess(max(a[3],b[3]),-10.)

 def test_alternate_safe_empty_lane_is_not_a_racing_gain(self):
    v,r,p,_,terminal=self.read('42/856/3')
    a=sweep(v,r,p,terminal,0); b=sweep(v,r,p,terminal,2)
    self.assertGreater(min(a[:5]),0); self.assertGreater(min(b[:5]),0)
    self.assertEqual((a[-1],b[-1]),(0.,0.))

 def test_entire_return_tube_exceeds_any_painted_abreast_width(self):
    for key in ('42/834/2','547197/827/2'):
        v,r,p,_,terminal=self.read(key)
        peer=next(q for q in p if q[0]==1)
        # TrackFrame mesh s280..470 gives exact paint-to-paint width
        # 16.00m. Corridor.white_bounds in r already removes nominal
        # width+safety and cannot be used as the physical road extent.
        limit=painted_abreast_horizon(16.0,v[8]+peer[6])
        self.assertTrue(3.30<limit<3.31)
        self.assertGreater(terminal+max(v[5],math.ceil(v[6]*60.)/60.),limit+.52)

 def test_own_and_peer_timestamps_refer_to_distinct_origins(self):
    # Same speed but a younger peer report. Treating both as young
    # wrongly leaves a full clear gap; advancing own separately puts
    # the bodies at the same physical station, so the sweep rejects.
    v=np.array([300,1,280,0,40,.1,.6,2.25,1.,60.,44.,60.,1.,1.])
    r=np.zeros((120,15)); r[:,0]=np.arange(120)
    r[:,1:5]=[-8.,8.,60.,12.]
    peer=np.asarray([[2,20,0,40,0,2.25,1.,0.]])
    self.assertLess(sweep(v,r,peer,.05,2)[3],-2.3)
    v[6]=.1
    self.assertGreater(sweep(v,r,peer,.05,2)[4],5.)

 def test_future_occupied_on_independent_alongside_control(self):
    v,r,p,prefix,terminal=self.read('547197/827/2')
    self.assertGreater(sweep(v,r,p,prefix,2)[-1],.58)
    self.assertLess(sweep(v,r,p,terminal,2)[3],-9.)
    v,r,p,prefix,_=self.read('547197/902/4')
    out=sweep(v,r,p,prefix,2)
    self.assertLess(out[4],0)
    self.assertGreater(out[-1],.6)

if __name__=='__main__':
 unittest.main()
