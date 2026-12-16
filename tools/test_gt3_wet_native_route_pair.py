"""Native stock corrective return vs opening trial, joint observed pose/pedals."""
import json
import math
from pathlib import Path
import unittest
import numpy as np
from gt3_wet_route_contract_lab import Reservation,resolve_command
from gt3_wet_rolling_prefix import certify

F=Path(__file__).parent/'fixtures/gt3_wet_native_route_pair.json'

def extents(row):
 L,W={22:(2.3445,1.0175),23:(2.2445,1.022)}[int(row['car'])]
 a,b=abs(math.sin(row['heading'])),abs(math.cos(row['heading']))
 return L*b+W*a, W*b+L*a

def summary(case):
 indexed={(q['tick'],int(q['car'])):q for q in case['drive']}
 rows=[q for q in case['drive'] if q['car']==23]
 paint=min(q['paint']-extents(q)[1] for q in rows)
 clear=[]
 for q in rows:
  r=indexed[(q['tick'],22)]
  el,ew=extents(q);ol,ow=extents(r)
  clear.append(max(abs(q['s']-r['s'])-el-ol,abs(q['t']-r['t'])-ew-ow))
 return rows,paint,min(clear)

class NativePair(unittest.TestCase):
 def setUp(self):self.d=json.loads(F.read_text(encoding='utf8'))

 def test_exact_stock_steers_and_advances_in_same_verified_samples(self):
  record=self.d['stock']
  rows,paint,gap=summary(record)
  self.assertEqual(len(rows),15)
  self.assertTrue(all(q['hit']==0. for q in rows))
  self.assertGreater(paint,.13)
  self.assertGreater(gap,4.52)
  self.assertLess(min(q['v'] for q in rows),106.)
  self.assertGreater(max(q['v'] for q in rows),129.)
  domain={q['tick']:q for q in record['lifecycle']}
  self.assertEqual(domain[4020]['owner'],'SideClearance')
  self.assertEqual(domain[4023]['owner'],'Scenario')
  self.assertEqual(domain[4023]['target_q'],0.)
  self.assertEqual(domain[4179]['decision'],'no_dive_or_tow_straight')

 def test_prior_opening_trial_loses_paint_and_not_equivalent_peer_state(self):
  _,paint,clear=summary(self.d['old_trial'])
  self.assertLess(paint,-4.)
  self.assertLess(clear,1.)
  self.assertTrue(any(q['owner']=='Engagement' and q['target_q']>4.7 for q in self.d['old_trial']['lifecycle']))

 def test_common_delayed_origin_and_real_nearby_peer_splice(self):
  d=self.d['same_pose']['4020']
  _,t,v,_,yaw,hl,hw,react,age,_,_=d['values']
  x,raw,_,_,r,l,k,_,g,_=np.array(d['frames']).T
  y=raw+t-raw[0]
  def check(cars,*,mixed=False):
   return certify(x,y,k,r,l,g,cars,v,yaw,hl,hw,age,react,.4,_mixed_clock_test=mixed)
  ok=check(d['cars'])
  self.assertEqual(ok[0],'prefix only')
  self.assertGreater(ok[-1],2.94)
  mixed=check(d['cars'],mixed=True)
  self.assertEqual(mixed[:2],('peer',22))
  self.assertAlmostEqual(mixed[2],.2666667,places=5)
  splice=[d['trial_22'] if car[0]==22 else car for car in d['cars']]
  actual_other_snapshot=check(splice)
  self.assertEqual(actual_other_snapshot[:2],('peer',22))
  self.assertAlmostEqual(actual_other_snapshot[2],.2833333,places=5)

 def test_atomic_tag_and_time_for_path_progress_read(self):
  x=np.arange(101.)
  q=Reservation('new route',x,.03*x,30.,2.,100.)
  p=resolve_command(q,.5)
  self.assertEqual(p.source,'new route')
  self.assertEqual(p.station,14.75)
  self.assertEqual(p.speed_mps,29.)
  self.assertAlmostEqual(p.lateral_m,.4425)
  self.assertIsNone(resolve_command(q,4.))
  self.assertIsNone(resolve_command(Reservation('authority absent',x,x,30.,0.,None),.1))

if __name__=='__main__':unittest.main()
