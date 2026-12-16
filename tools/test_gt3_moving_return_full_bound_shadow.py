import unittest
from pathlib import Path
from gt3_moving_return_full_bound_shadow import assess,full_rows,static

class HeldReturnGeometry(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
    src=Path(__file__).parent/'fixtures/gt3_full_held_route_42.txt'
    cls.data={(t,e):(v,owner,flags,m,road) for t,e,v,owner,flags,m,road in full_rows(src)}
 def test_real_window_maintains_paint_and_physical_space_under_modest_drive(self):
    for ti in (5130,5142,5160):
        v,owner,fl,m,r=self.data[ti,10]
        self.assertEqual(owner,'Engagement')
        self.assertEqual(m[:3],(11,11,'FreeAir'))
        self.assertTrue(fl[-1])
        self.assertLess(abs(v[8]),.02)
        self.assertGreater(v[3]-v[6],.6) # Requested offset stale; not a receipt.
        self.assertGreater(static(v,r)[1],2.5)
        arch=assess(v,m,r,1.)
        self.assertGreater(arch[0],2.85)
        self.assertGreater(arch[4],6.7)
        self.assertGreater(min(peer[2] for peer in arch[-1]),5.3)
        self.assertLess(min(peer[1] for peer in arch[-1]),-1.) # not a new move certificate
 def test_peer_and_raw_paint_are_true_blocks_in_matched_negative(self):
    v,_,_,m,r=self.data[4920,15]
    self.assertLess(static(v,r)[0],-1.65)
    a=assess(v,m,r,1.)
    self.assertLess(a[0],-.35)
    self.assertEqual(a[-1][0][0],14)
    self.assertLess(a[-1][0][2],-.60)
 def test_revoke_before_endpoint_while_path_still_physically_clear(self):
    v,_,_,m,r=self.data[5189,10]
    self.assertIsNotNone(assess(v,m,r,1.))
    v,_,_,m,r=self.data[5190,10]
    self.assertGreater(static(v,r)[1],2.6)
    self.assertIsNone(assess(v,m,r,1.))

 def test_does_not_cross_unapproved_path_completion(self):
    v,_,_,m,r=self.data[5220,10]
    self.assertGreater(static(v,r)[1],2.8)
    self.assertIsNone(assess(v,m,r,1.))

if __name__=='__main__':unittest.main()
