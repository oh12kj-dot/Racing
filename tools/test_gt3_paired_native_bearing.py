"""Positive genuine overlap and conservative occupied stock controls."""
import json
from pathlib import Path
import unittest
import numpy as np
from gt3_paired_native_funnel import screen,shapes

class ActualBearing(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.d=json.loads((Path(__file__).parent/'fixtures/gt3_paired_native_42.json').read_text(encoding='utf8'))
 def row(self,t):
  q=self.d[str(t)]
  return q['tick'],q['car'],q['values'],q['sample'],q['clear'],np.array(q['frames']),q['peers']
 def test_observed_side_not_offset_from_nominal_racing_line(self):
  r=self.row(834);p=next(c for c in r[-1] if c[0]==1)
  self.assertGreater(r[2][4],3.30) # signed offset from solo (positive)
  self.assertGreater(p[2]-r[2][1],5.08) # physically closer to rival if increased
  self.assertLess(p[1],3.52)
  z,zc=shapes(r[2],r[5],r[-1])['stock zero']
  a,ac=shapes(r[2],r[5],r[-1])['away from real peer, same handoff']
  self.assertTrue(np.all(a<=z))
  self.assertTrue(np.array_equal(a[r[5][:,0]>=r[2][5]],z[r[5][:,0]>=r[2][5]]))
  self.assertEqual(screen(r,'away from real peer, same handoff',.6)[0],[])
  self.assertGreater(screen(r,'away from real peer, same handoff',.6)[1][2],.895)
  self.assertEqual(screen(r,'away from real peer, same handoff',1)[0][0][-1],1)
  actual=self.d['834']['actual']
  self.assertGreater(actual[-1][1],r[2][5]+10.)
  self.assertGreater(min(q[-1][1][0] for q in actual),3.09)
  self.assertGreater(min(q[-1][0] for q in actual),1.27)
  self.assertGreater(min(q[-3] for q in actual),8.90)
 def test_no_new_permission_when_observed_body_is_in_way(self):
  r=self.row(1057)
  n=screen(r,'away from real peer, same handoff',.6)[0][0]
  self.assertEqual((n[0],n[1],n[-1]),('peer',0.0,6))
  self.assertEqual(screen(self.row(988),'away from real peer, same handoff',.6)[0][0][-1],11)
if __name__=='__main__':unittest.main()
