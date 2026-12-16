"""Exact same-clock native StartYield positive and true convergence control."""
import json
from pathlib import Path
import unittest

from gt3_paired_yield_shadow import assess

class YieldShadow(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.d=json.loads((Path(__file__).parent/'fixtures/gt3_paired_yield_shadow.json').read_text(encoding='utf8'))
 def case(self,key):
  d=self.d[key]
  base,legacy,substituted,closure,peer,u=d['trace']
  base=base.copy()
  base[9]=float(base[9])
  return assess((base,legacy,substituted,closure,peer,u)),d['native_replay']
 def test_same_rust_cap_law_excludes_only_disjoint_observed_pair(self):
  quiet=self.d['42/837']['existing_rust_law']
  self.assertTrue(quiet['separated'])
  n,q=quiet['old_and_exclusion']
  self.assertAlmostEqual(n[0],29.564,places=3)
  self.assertIsNone(q)
  for k in ('547197/933','547197/942'):
   held=self.d[k]['existing_rust_law']
   self.assertFalse(held['separated'])
   self.assertEqual(*held['old_and_exclusion'])
 def test_unconditional_solo_crossing_not_supported_by_observed_peer(self):
  x,native=self.case('42/837')
  self.assertTrue(x['implied'])
  self.assertEqual(x['ordinary'],float('inf'))
  self.assertAlmostEqual(x['cap'],106.431,places=3)
  self.assertLess(x['dot'],0.)
  self.assertGreater(x['body_prefix'][0],2.51)
  self.assertGreater(x['alternative_body_prefix'][0],2.78)
  self.assertEqual(x['native'],x['wrong_destination'])
  self.assertIsNone(x['instantaneous_closure'])
  self.assertGreater(float(native['br']),.66)
 def test_genuine_prospect_is_not_suppressed_even_when_noses_already_overlap(self):
  x,native=self.case('547197/942')
  self.assertTrue(x['implied'])
  self.assertEqual(x['ordinary'],float('inf'))
  self.assertGreater(x['dot'],2.6)
  self.assertLess(x['body_prefix'][0],-.39)
  self.assertLess(x['alternative_body_prefix'][0],-.88)
  self.assertEqual(x['native'],x['wrong_destination'])
  self.assertIsNone(x['instantaneous_closure']) # illustrates the unsafe broad bypass
  self.assertGreater(float(native['br']),.64)
 def test_new_shape_does_not_borrow_stock_margin_when_its_own_body_collides(self):
  x,_=self.case('547197/933')
  self.assertGreater(x['body_prefix'][0],.10)
  self.assertLess(x['alternative_body_prefix'][0],-.53)

if __name__=='__main__':unittest.main()
