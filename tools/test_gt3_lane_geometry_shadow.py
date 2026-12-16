"""Native observed route geometry and the coupled feasibility negative."""
import json
import unittest
from pathlib import Path
import numpy as np
from scipy.interpolate import CubicSpline
from gt3_lane_geometry_shadow import evaluate,flatten_between,mirror_lane,side_fit,non_actuated_brake_need

FIXTURE=Path(__file__).parent/'fixtures/gt3_lane_clamp_42.json'

class Geometry(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.d=json.loads(FIXTURE.read_text(encoding='utf8'))
  cls.f=np.array(cls.d['f'])
  cls.authoring=np.array(cls.d['authoring'])
 def origin(self,tick):
  k,v,clear,span,route,others=self.d['origins'][str(tick)]
  return k,v,clear,span,np.array(route),others
 def test_source_lower_shared_centre_knot_and_world_radius(self):
  st=self.f[:,0]
  i=int(np.where(st==951)[0][0])
  self.assertLess(self.authoring[i,0],self.authoring[i,1])
  self.assertAlmostEqual(self.authoring[i,3],self.authoring[i,1],places=7)
  self.assertGreater(self.authoring[i+1,0],self.authoring[i+1,1])
  self.assertAlmostEqual(self.authoring[i+1,3],self.authoring[i+1,0],places=7)
  self.assertLess(max(np.abs(self.authoring[:,5]-self.authoring[:,8])),.0012)
  self.assertAlmostEqual(self.f[i+1,7],.025198,places=6)
  self.assertAlmostEqual(self.f[i+1,8],.025086,places=6)

 def test_fixed_jets_and_monotone_frame_interpolation_but_edge_rejects_opposite_lane(self):
  x=self.f[:,0]
  shape,base,curve=flatten_between(x,self.f[:,1],925.,980.)
  for s in (925.,980.):
   for order in range(3):
    self.assertAlmostEqual(float(curve(s,order)),float(base(s,order)),places=11)
  r=evaluate(self.f,base,shape)
  self.assertGreater(r['old'][0],.026)
  self.assertLess(r['smooth'][0],.00535)
  self.assertGreater(r['smooth'][1],3.53)
  self.assertGreater(r['smooth'][2],.999)
  for hz in (60,144):
   st=925.+np.arange(0.,.88,1./hz)*61.3624789
   X,Z,LX,LZ=[CubicSpline(x,self.f[:,i]) for i in (2,3,4,5)]
   pos=np.array([X(st)+LX(st)*shape(st),Z(st)+LZ(st)*shape(st)]).T
   tang=np.array([X(st[1:],1),Z(st[1:],1)]).T
   self.assertTrue(np.all(np.sum(np.diff(pos,axis=0)*tang,axis=1)>0.))
  other=mirror_lane(self.f,self.authoring)
  cp,orig,_=flatten_between(x,other,925.,980.)
  r=evaluate(self.f,orig,cp)
  self.assertGreater(r['smooth'][2],.988)
  self.assertLess(r['smooth'][1],-.7) # preserve edge veto, do not blanket-approve

 def test_actual_side_peer_has_shared_safe_prefix_with_no_terminal_permission(self):
  x=self.f[:,0]
  shape,base,_=flatten_between(x,self.f[:,1],925.,980.)
  native=self.origin(1662)
  p=next(z for z in native[-1] if z[0]==4)
  self.assertLess(abs(p[1]),.1)
  self.assertGreater(abs(p[2]-native[1][1]),2.9)
  short=side_fit(self.f,base,shape,native)
  self.assertEqual(short['veto'],[None,None])
  self.assertTrue(all(.164<=z<=.165 for z in short['margin']))
  extended=side_fit(self.f,base,shape,native,hmax=1.5)
  self.assertEqual(extended['veto'][0][:2],('peer',6))
  self.assertEqual(extended['veto'][1][:2],('peer',6))
  veto=side_fit(self.f,base,shape,self.origin(1680))['veto']
  self.assertTrue(all(a[:2]==('peer',6) for a in veto))
  brake=non_actuated_brake_need(self.f,shape,self.origin(1560))
  self.assertTrue(3.3<brake[0]<3.4)
  coupled=side_fit(self.f,base,shape,self.origin(1560),hmax=2.3,brake=brake[0])
  # Pre-mesh pose alignment is extrapolated by 11.48m; this keeps the
  # negative illustrative only and does not certify any active authority.
  self.assertEqual(coupled['veto'][1][:2],('peer',4))

if __name__=='__main__':unittest.main()
