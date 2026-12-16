"""Read-only wet owner/edge observations. No controller variant is enabled."""
import json
import unittest
from pathlib import Path
import numpy as np
from test_gt3_held_corridor import solve

def assess(label):
    p=Path(__file__).parent/'fixtures/gt3_wet_reservation_witness.json'
    d=json.loads(p.read_text(encoding='utf8'))[label]
    frames=np.array(d['frames']); cars=d['cars']
    paths, dims, road, sweep, _=solve((*d['values'],frames,cars))
    l0,w0,k0=dims(paths['existing'])
    l,w,k=dims(paths['corridor_relative'])
    v=np.minimum(d['values'][3],frames[:,7])
    use=lambda curve:np.max(v*v*np.abs(curve)/frames[:,8])
    return d,road(paths['existing'],w0),road(paths['corridor_relative'],w),use(k0),use(k),sweep(paths['corridor_relative'],l,w,cars,(paths['existing'],l0,w0))

class WetReservations(unittest.TestCase):
    def test_transient_widening_is_not_a_long_lived_road_reservation(self):
        d,old,relative,_,use,blocker=assess("new_outward_request")
        self.assertEqual(d['owner'],"Engagement")
        self.assertLess(old[1],-2.8)
        self.assertGreater(relative[1],4.5)
        self.assertGreater(use,2.1)
        self.assertEqual(blocker[0],22)
        self.assertAlmostEqual(blocker[1],.367,places=3)

    def test_existing_temporary_side_guide_can_remain_legal_without_new_commit(self):
        d,old,_,use,_,_=assess("bounded_side_clearance")
        self.assertEqual(d['owner'],"SideClearance")
        self.assertGreater(old[0],.65)
        self.assertLess(use,.8)

    def test_slow_stale_hold_can_fail_even_without_lateral_force_limit(self):
        d,old,relative,use,_,blocker=assess("slow_blocked")
        self.assertEqual(d['owner'],"Engagement")
        self.assertLess(d['values'][3],8.2)
        self.assertLess(use,1.)
        self.assertLess(old[1],-.65)
        self.assertLess(relative[1],-.55)
        self.assertEqual(blocker[0],10)
        self.assertEqual(blocker[1],0.)

if __name__=='__main__':
    unittest.main()

