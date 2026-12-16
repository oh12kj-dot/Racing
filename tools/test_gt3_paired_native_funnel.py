"""Paired production launch: evidence only; do not grant a route from a prefix."""
import json
import unittest
from pathlib import Path
import numpy as np
from gt3_paired_native_funnel import screen,shapes

class FunnelTests(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.d=json.loads((Path(__file__).parent/'fixtures/gt3_paired_native_40493.json').read_text(encoding='utf8'))

 def row(self,tick):
  w=self.d[str(tick)]
  return w['tick'],w['car'],w['vals'],w['sample'],w['clear'],np.array(w['frames']),w['peers']

 def test_nonzero_interior_and_unchanged_zero_handoff_with_native_fallback(self):
  r=self.row(848)
  self.assertTrue(r[4])
  sh=shapes(r[2],r[5])
  z,curve=sh['stock zero']
  side,curve1=sh['retain within original handoff']
  post=r[5][:,0]>=r[2][5]
  self.assertGreater((side-z).max(),2.)
  self.assertTrue(np.array_equal(z[post],side[post]))
  self.assertEqual(z[0],side[0])
  self.assertEqual(screen(r,'stock zero',.6,True)[0],[])
  self.assertEqual(screen(r,'retain within original handoff',.6,True)[0],[])
  self.assertGreater(screen(r,'retain within original handoff',.6,True)[1][2],1.17)
  native=self.d['848']['actual_stock_shadow']
  self.assertGreater(native[-1][1],r[2][5]+10.)
  self.assertTrue(all(a[7]==0. for a in native))
  self.assertGreater(min(a[-2][0] for a in native),1.90)
  self.assertGreater(min(a[-1][0] for a in native),1.94)
  self.assertGreater(min(a[-1][1][0] for a in native),9.51)
  self.assertGreater(min(a[-3] for a in native),7.31)

 def test_existing_occupied_window_still_blocks_both_before_fallback(self):
  r=self.row(840)
  self.assertFalse(r[4])
  z=screen(r,'stock zero',.9,True)[0][0]
  c=screen(r,'retain within original handoff',.9,True)[0][0]
  self.assertEqual((z[0],z[-1]),('peer',2))
  self.assertEqual((c[0],c[-1]),('peer',2))
  self.assertGreater(c[1],z[1])

 def test_real_near_abreast_peer_rejects_interior_shape_even_when_static_zero_is_clear(self):
  r=self.row(935)
  self.assertTrue(r[4])
  pair=next(c for c in r[-1] if c[0]==7)
  self.assertLess(abs(pair[1]),.81)
  self.assertGreater(abs(pair[2]-r[2][1]),4.1)
  z=screen(r,'stock zero',.6,True)[0][0]
  c=screen(r,'retain within original handoff',.6,True)[0][0]
  self.assertEqual(c[-1],7)
  self.assertLess(c[1],z[1])

if __name__=='__main__':unittest.main()
