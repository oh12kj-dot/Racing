import unittest
from local_terminal_capacity import local_run
class LocalCase(unittest.TestCase):
    def cfg(self, gap, v=50., rear=False):
        cars={1:(2100.,0.,v,0.,0.),2:(2100.+gap,0.,v,0.,0.)}
        if rear:cars[3]=(2080.,0.,v,0.,0.)
        return local_run(cars,{},1,2,None)
    def test_enough_headway_remains_feasible(self):
        self.assertEqual(self.cfg(80.)[0],0.)
    def test_small_gap_requires_right_to_reject(self):
        self.assertGreater(self.cfg(8.)[0],10.)
    def test_additional_rear_constraint_cannot_improve_feasible_set(self):
        self.assertGreaterEqual(self.cfg(25.,rear=True)[0],self.cfg(25.)[0])
if __name__=='__main__':unittest.main()
