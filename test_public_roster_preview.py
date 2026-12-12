import unittest,copy
from test_roster_perceived_preview import RosterCases as Fixture,peer
from public_roster_preview import assess,summary
P=[(max(43.,72.-max(0,i-9)*3.2),0.,0.) for i in range(30)]
class PublicTests(unittest.TestCase):
    def setUp(self):
        r=Fixture();r.setUp()
        self.f={i:p for i,p in r.f.items()}; self.f[8]['brake']=0.
    def result(self,f=None):
        return {i:summary(rows,18) for i,rows in assess(18,self.f if f is None else f,P).items()}
    def test_separated_through_same_brake_wave(self):
        f=copy.deepcopy(self.f)
        for i in (9,11,15,12,8):f[i]['t']+=3.6
        self.assertEqual([],self.result(f)[0.][2])
    def test_established_clean_pass(self):
        f=copy.deepcopy(self.f)
        for i in (9,11,15,12,8): f[i]['t']+=3.6
        f[9]['ds']=4.;f[18]['sd']=72.
        self.assertEqual([],self.result(f)[0.][2])
    def test_mirror_exact(self):
        f={i:dict(p,t=-p['t'],yaw=-p['yaw'],td=-p['td']) for i,p in self.f.items()}
        self.assertEqual(self.result(),self.result(f))
    def test_rear_counted(self):
        f=copy.deepcopy(self.f)
        f[13]=peer(-6.,0.,78.)
        self.assertIn((13,18),self.result(f)[2.][2])
if __name__=='__main__':unittest.main()


