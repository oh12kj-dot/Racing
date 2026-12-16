"""Diagnostic data-only checks. No native actuation is changed."""
import unittest
import numpy as np

from gt3_wet_route_contract_lab import Reservation,choose,direct_lawful_pass
from gt3_wet_rolling_prefix import ease

class RouteContract(unittest.TestCase):
 def setUp(self):
  x=np.arange(0.,160.)
  self.original=Reservation('engagement-old',x,np.full_like(x,6.5),20.,0.,None)
  self.proposed=Reservation('engagement-settle',x,6.5*(1.-ease((x-65.)/75.)),20.,0.,145.)
  self.gates=dict(action_margin=True,proposed_prefix=True,fallback_prefix=True,terminal_valid=True,physical_emergency=False)

 def test_real_thing_to_pass_with_replayed_observation_and_safe_fallback(self):
  steps,edge,gap,end=direct_lawful_pass()
  self.assertTrue(all(p[0]=='prefix only' and f[0]=='prefix only' for _,p,f in steps))
  self.assertEqual(len(steps),37)
  self.assertGreater(edge,.9)
  self.assertGreater(gap,70.)
  self.assertEqual(end,0.)
  self.assertEqual(choose(self.original,self.proposed,**self.gates).reserved_source,'engagement-settle')

 def test_transient_side_protection_left_durable_intent_intact(self):
  req={**self.gates,'physical_emergency':True}
  result=choose(self.original,self.proposed,**req)
  self.assertEqual((result.transient_source,result.reserved_source),('side_or_brake','engagement-old'))

 def test_short_clear_prefix_does_not_replace_plan_without_an_observed_fallback(self):
  for failing in ('terminal_valid','fallback_prefix','action_margin','proposed_prefix'):
   req={**self.gates,failing:False}
   self.assertEqual(choose(self.original,self.proposed,**req).reserved_source,'engagement-old')

if __name__=='__main__':unittest.main()
