import copy, unittest
from roster_perceived_preview import sample

def peer(ds,t,v,a=0.,yaw=0.,td=0.):
    return dict(ds=ds,t=t,sd=v,brake=a,yaw=yaw,hl=2.5033,hw=1.025,td=td)

class RosterCases(unittest.TestCase):
    def setUp(self):
        self.ego=18
        self.f={18:dict(peer(0.,0.,68.65),a=17.12),9:peer(16.28,.02,70.03),
          11:peer(29.69,.03,68.35),15:peer(47.83,.25,65.1),
          12:peer(54.18,.12,64.91),8:peer(68.4,.05,64.,17.3),
          13:peer(-49.72,.16,67.42)}
    def risks(self, f=None):
        return [dict() if q is None else q[1] for q in sample(self.f if f is None else f,self.ego)]
    def test_same_lane_full_wave(self):
        self.assertTrue(all((18,9) in q for q in self.risks()))
    def test_same_pace_parallel(self):
        f=copy.deepcopy(self.f)
        for i in (9,11,15,12,8):f[i]['t']+=3.6
        self.assertTrue(all(not q for q in self.risks(f)))
    def test_established_passing_with_wave_in_neighbor_lane(self):
        f=copy.deepcopy(self.f)
        for i in (9,11,15,12,8):f[i]['t']+=3.6
        f[9]['ds']=4.;f[18]['sd']=72.
        self.assertTrue(all(not q for q in self.risks(f)))
    def test_no_wave_does_not_assert_contact(self):
        f=copy.deepcopy(self.f); f[8]['brake']=0.
        self.assertTrue(all(not q for q in self.risks(f)))
    def test_mirrored(self):
        mirrored={i:dict(p,t=-p['t'],yaw=-p['yaw'],td=-p['td']) for i,p in self.f.items()}
        self.assertEqual(self.risks(),self.risks(mirrored))
    def test_near_rear_must_be_evaluated(self):
        f=copy.deepcopy(self.f); f[13]['ds']=-13.;f[13]['sd']=69.5
        self.assertTrue(all((13,18) in q for q in self.risks(f)))
if __name__=='__main__':unittest.main()
