import math,unittest
from wave_calibrate import verdict
class ForecastVerdict(unittest.TestCase):
    def test_missing_not_clear(self):
        self.assertEqual(verdict([(2.,3.,math.inf)],False),'incomplete')
        self.assertEqual(verdict([None],True),'incomplete')
    def test_conflict_disagreement_not_clear(self):
        self.assertEqual(verdict([(6.,6.,math.inf),(-1.,-1.,2.)],True),'incomplete: possible closure')
    def test_severe_spread_not_clear(self):
        self.assertEqual(verdict([(6.,6.,math.inf),(3.,3.,math.inf)],True),'incomplete: spread')
    def test_agreed_warnings_and_stable_clear(self):
        self.assertEqual(verdict([(2.,3.,math.inf),(3.,4.,math.inf)],True),'clear')
        self.assertEqual(verdict([(0.2,0.2,2.1),(-.2,-.2,2.)],True),'warning')
if __name__=='__main__':unittest.main()
