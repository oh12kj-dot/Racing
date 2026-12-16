"""Frozen route/steering authority trace, not a full runtime test."""
import ast,json,re,unittest
from pathlib import Path

class Authority(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
    cls.saved=json.loads((Path(__file__).parent/'fixtures/gt3_atomic_steer_authority.json').read_text(encoding='utf8'))
 def receipt(self,key,row):
    line=self.saved[key][row]
    times=re.findall(r'\[[^\[\]]+\]',line)
    parsed=[ast.literal_eval(z) for z in times[:3]]
    caps=[float(z) for z in times[-1][1:-1].split(',')]
    return line.split(',')[:8],parsed,caps

 def test_side_conflict_is_real_but_excluded_from_ordinary_fix(self):
    act,(now,stabilise,aim),cap=self.receipt('G5-42','1067/15')
    self.assertEqual(now[1:4],[now[1]]*3)
    self.assertEqual(now[4:7],[now[4]]*3)
    self.assertEqual(aim[2],aim[3])
    self.assertGreater(aim[1]-aim[3],.21)
    self.assertEqual(cap[0],cap[2])
    self.assertGreater(cap[0]-cap[1],7.8)
    self.assertEqual(float(act[6]),0.)
 def test_no_path_bound_decision_keeps_both_equal(self):
    _act,(_now,_stable,aim),cap=self.receipt('G5-42','856/3')
    self.assertEqual(aim[2],aim[3])
    self.assertEqual(cap,[cap[0]]*4)
 def test_open_peer_visible_only_on_active_route_in_two_seeds(self):
    for md,row in [('G5-40493','980/5'),('G8-66231','1032/5')]:
        act,(now,_,aim),cap=self.receipt(md,row)
        self.assertEqual(now[1:4],[now[1]]*3)
        self.assertEqual(aim[2],aim[3])
        self.assertNotAlmostEqual(aim[1],aim[3])
        self.assertEqual((cap[0],cap[2]),(float('inf'),float('inf')))
        self.assertLess(cap[1],50.)
        self.assertEqual(float(act[5]),1.)

if __name__=='__main__':
 unittest.main()
