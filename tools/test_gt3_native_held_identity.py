import unittest
from pathlib import Path
from gt3_moving_return_full_bound_shadow import split,rustliteral

def reads():
 path=Path(__file__).parent/'fixtures/gt3_held_identity_native_42.txt'
 for l in path.read_text(encoding='utf8').splitlines():
    x=split(l)
    yield (int(x[1]),int(x[2])),[float(v) for v in x[3:13]],rustliteral(x[-2]),rustliteral(x[-1])

class Identity(unittest.TestCase):
 def test_owned_held_identity_fixes_alignment_only(self):
    cases={k:(vals,flags,near) for k,vals,flags,near in reads()}
    for t in (5130,5160,5189,5190):
        v,fl,near=cases[t,10]
        self.assertAlmostEqual(v[2],3.)
        self.assertAlmostEqual(v[4],2.3852721)
        self.assertEqual(fl,[False,True,False,False])
        self.assertEqual([p for p in near if p[0]==11][0][-1],True)
    previous=cases[5189,10][-1]
    expiry=cases[5190,10][-1]
    self.assertIn(8,[p[0] for p in previous])
    self.assertNotIn(8,[p[0] for p in expiry])
    self.assertTrue(any(p[0] in (14,15) and not p[-1] for p in expiry))
 def test_real_blocked_cannot_be_reclassified_by_fixing_identity(self):
    cases={k:(vals,flags,near) for k,vals,flags,near in reads()}
    _,fl,near=cases[4920,15]
    self.assertEqual(fl,[False,False,False,False])
    self.assertTrue(any(p[0]==14 and not p[-1] for p in near))

if __name__=='__main__':unittest.main()
