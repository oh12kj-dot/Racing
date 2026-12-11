import unittest
import numpy as np

from gt3_shadow_paths import Body, Car, Rail, TT, assess, candidate, extents, project, wrapped_diff, sustained_index

from gt3_shadow_forecast import hybrid_traffic
from gt3_shadow_replay import observed_witness

BODY=Body(4.6,2.0)
def rail(wl=7.,wr=7.,bottleneck=None):
    x=np.arange(0.,1001.)
    left=np.full_like(x,wl)
    right=np.full_like(x,wr)
    if bottleneck:
        low,high,width=bottleneck
        left[(x>=low)&(x<=high)]=width
        right[(x>=low)&(x<=high)]=width
    return Rail(1000.,x,np.zeros_like(x),np.full_like(x,36.),left,right,np.zeros_like(x))
def car(i,s,t,v,heading=0.):
    return Car(i,s,t,v,heading,BODY)

class ShadowCases(unittest.TestCase):
    def test_wrap_signed_gap(self):
        self.assertEqual(wrapped_diff(5.,995.,1000.),10.)
        self.assertEqual(wrapped_diff(995.,5.,1000.),-10.)

    def test_normal_wide_lane_is_not_rejected(self):
        rs=[rail()]*3
        r=assess(car(0,60.,0.,30.),car(1,88.,0.,24.),[],rs,3.)
        self.assertIn("right",r["usable_sides"])
        self.assertIn("left",r["usable_sides"])
        self.assertEqual(r["status"],"side_candidate_requires_replan")

    def test_narrow_apex_warns_on_hold(self):
        rs=[rail(bottleneck=(180.,420.,2.05))]*3
        r=assess(car(0,60.,0.,30.),car(1,88.,0.,28.),[],rs,3.0)
        self.assertLess(r["candidates"]["legacy"]["road_margin"],0.)
        self.assertFalse(r["usable_sides"])
        self.assertTrue(r["candidates"]["follow"]["usable"])

    def test_nose_checks_next_corridor_segment(self):
        r=rail(bottleneck=(180.,200.,1.2))
        x=np.array([176.,178.,180.])
        t=np.array([.8,.8,.8])
        _,_,m=extents(BODY,r,x,t,0.)
        self.assertGreater(m[0],0.)
        self.assertLess(m[1],0.)

    def test_occupied_side_room_not_stolen(self):
        rs=[rail()]*3
        r=assess(car(0,60.,0.,30.),car(1,88.,0.,24.),[car(2,60.,2.5,30.)],rs,3.)
        self.assertFalse(r["candidates"]["left"]["near_clear"])
        self.assertEqual(r["candidates"]["left"]["blocker"],2)
        self.assertTrue(r["candidates"]["right"]["near_clear"])

    def test_earlier_braking_changes_prediction_not_input(self):
        rs=[rail()]*3
        other=car(1,20.,0.,30.)
        ordinary=project(other,rs,20.,False)
        early=project(other,rs,20.,True)
        self.assertLess(early[0][int(1.0/.10)],ordinary[0][int(1.0/.10)])
        self.assertEqual(other.v,30.)

    def test_lateral_hold_stays_active_until_longitudinally_clear(self):
        rs=[rail()]*3
        ego=car(0,60.,2.6,28.)
        opp=car(1,60.,0.,30.)
        traffic={1:tuple(project(opp,rs,60.,early) for early in (False,True))}
        r=candidate("retreat",ego,opp,rs,traffic)
        self.assertIsNotNone(r["retreat_sec"])
        self.assertGreater(r["retreat_sec"],1.0)
        self.assertTrue(r["usable"])

    def test_glimpse_of_return_gap_does_not_allow_return(self):
        self.assertIsNone(sustained_index(np.array([False,True,True,False,True]),3))
        self.assertEqual(sustained_index(np.array([False,True,True,True,False]),3),3)

    def test_hybrid_declines_to_extrapolate_acceleration_past_two_seconds(self):
        rs=[rail()]*3
        c=Car(1,30.,0.,27.,0.,BODY,0.,-4.)
        h=hybrid_traffic(c,rs,c.s)[0]
        old=project(c,rs,c.s)
        self.assertLess(h[0][10],old[0][10])
        np.testing.assert_array_equal(h[0][20:],old[0][20:])
        np.testing.assert_array_equal(h[2][20:],old[2][20:])

    def test_hybrid_keeps_original_long_range_guard(self):
        rs=[rail()]*3
        c=Car(1,30.,0.,27.,0.,BODY,0.,-4.)
        h=hybrid_traffic(c,rs,c.s)
        for ix,early in ((3,False),(4,True)):
            old=project(c,rs,c.s,early=early)
            np.testing.assert_array_equal(h[ix][0][13:],old[0][13:])

    def test_sustained_brake_has_an_extra_occupancy_branch_not_new_nominal(self):
        rs=[rail()]*3
        c=Car(1,30.,0.,27.,0.,BODY,0.,-5.)
        normal=hybrid_traffic(c,rs,c.s)
        guarded=hybrid_traffic(c,rs,c.s,braking_guard=True)
        self.assertEqual(len(guarded),7)
        np.testing.assert_array_equal(guarded[0][0],normal[0][0])
        self.assertLess(guarded[-1][0][23],normal[2][0][23])
        neutral=car(1,30.,0.,27.)
        self.assertEqual(len(hybrid_traffic(neutral,rs,neutral.s,braking_guard=True)),5)

    def test_replay_witness_can_reject_cross_lap_overlap(self):
        # The shadow prefix is checked only by the evaluator, never fed back.
        f=[{"s":"1", "t":"0", "pit":"0", "run":"0", "heading":"0"},
           {"s":"999", "t":"0", "pit":"0", "run":"0", "heading":"0"}]
        arr=tuple(np.array([v]) for v in (1.,0.,2.3,1.))
        self.assertEqual(observed_witness(arr,[f],0,0,1000.,[BODY]*3),
                         {"car":2,"seconds":0.})
        f[1]["t"]="3"
        self.assertIsNone(observed_witness(arr,[f],0,0,1000.,[BODY]*3))

    def test_stable_output_not_dependent_on_neighbor_iteration(self):
        rs=[rail()]*3
        a,b=car(2,100.,-2.,24.),car(5,33.,1.,26.)
        e,o=car(0,60.,0.,30.),car(1,88.,0.,24.)
        self.assertEqual(assess(e,o,[a,b],rs,3.),assess(e,o,[b,a],rs,3.))

if __name__=="__main__":
    unittest.main()
