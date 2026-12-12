import unittest
from prospective_capacity import *
class Approach(unittest.TestCase):
    def test_civilized_same_lane_joint(self):
        vs=[(4,78.,36.,13.),(2,52.,36.,13.),(3,26.,36.,13.),(1,0.,36.,13.)]
        out=challenge(vs,2)
        self.assertTrue(all(q[3] for q in out))
        self.assertAlmostEqual(common_schedule(vs,2).x[-1],0.)
    def test_compressed_train_has_no_smooth_escape(self):
        vs=[(4,0.,65.,17.),(2,-13.,68.,16.),(3,-26.,70.,15.),(1,-39.,71.,15.)]
        out=challenge(vs,2)
        self.assertTrue(all(not q[3] for q in out))
    def test_ids_do_not_define_lanes_or_priority(self):
        a=[(1,30.,53.,17.),(2,15.,54.,17.),(3,0.,54.,17.)]
        b=[(521,30.,53.,17.),(23,15.,54.,17.),(13,0.,54.,17.)]
        self.assertEqual(challenge(a,2),challenge(b,23))
    def test_parallel_equal_speed_needs_no_platoon_control(self):
        from wave_world_bodies import world,body_gap
        a=world(3070.,-1.,0.,1);b=world(3070.,2.4,0.,2)
        self.assertGreater(body_gap(a,b)[1],1.)
        self.assertTrue(all(q[3] for q in challenge([(1,0.,65.,17.)],1)))
    def test_separated_pass_same_body_constraints(self):
        from wave_world_bodies import world,body_gap
        for diff in (-5.,0.,5.):
            a=world(3080.,-1.,0.,1);b=world(3080.+diff,2.4,0.,2)
            self.assertGreater(body_gap(a,b)[2],1.)
        self.assertTrue(all(q[3] for q in challenge([(2,0.,68.,17.)],2)))
if __name__=='__main__':unittest.main()
