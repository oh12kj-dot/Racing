import unittest
from wave_world_bodies import LENGTH,world,body_gap,reserve_warning,wrapd
class BodyProjection(unittest.TestCase):
    def test_station_wrap(self):
        self.assertAlmostEqual(wrapd(2.-(LENGTH-1.)),3.,places=8)
    def test_closed_boundary_overlap(self):
        a=world(LENGTH-2.,0.,0.,18);b=world(1.,0.,0.,9)
        self.assertTrue(reserve_warning(*body_gap(a,b)))
    def test_axial_short_gap_warns(self):
        a=world(3100.,-4.5,0.,18); b=world(3105.6,-4.5,0.,9)
        self.assertTrue(reserve_warning(*body_gap(a,b)))
    def test_side_clear_with_smaller_gap(self):
        a=world(3100.,-4.5,0.,18); b=world(3100.,-2.,0.,9)
        self.assertFalse(reserve_warning(*body_gap(a,b)))
    def test_overlap_is_symmetric(self):
        a=world(3100.,-4.5,.1,18); b=world(3103.,-4.2,-.17,9)
        self.assertAlmostEqual(body_gap(a,b)[2],body_gap(b,a)[2],places=8)
if __name__=='__main__':unittest.main()
