"""Read-only measured route/traffic geometry fixture; no controller imports this."""
import json
import math
import unittest
from pathlib import Path
import numpy as np

def solve(data):
 tick,station,t,v,q,yaw,hl,hw,reaction,age,span,fr,cars=data
 x,old,wr,wl,r,l,k,profile,lat=fr.T
 error=t-old[0]
 old=old+error
 c=(t+wr[0])/(wl[0]+wr[0])
 # Track-centred rather than carrying fixed offset to an evolving ideal line.
 anchor=-wr+c*(wl+wr)
 u=np.clip(x/span,0,1)
 smooth=u*u*u*(10+u*(-15+6*u))
 paths={'existing':old,'corridor_relative':old+smooth*(anchor-old)}
 def footprint(y):
  dy=np.gradient(y,x,edge_order=2)
  ddy=np.gradient(dy,x,edge_order=2)
  # The position samples are in the track's Frenet frame, not Cartesian.
  track_factor=1-k*y
  ypath=np.arctan2(dy,track_factor)
  # Envelope screen is deliberately conservative; final Rust steering fit
  # must use the exact production curvature algebra, not this numerical probe.
  kya=(k+np.gradient(ypath,x,edge_order=2))/np.sqrt(track_factor*track_factor+dy*dy)
  ever_w=abs(math.cos(yaw))*hw+abs(math.sin(yaw))*hl
  w=np.maximum(ever_w,abs(np.cos(ypath))*hw+abs(np.sin(ypath))*hl)
  l0=abs(np.cos(ypath))*hl+abs(np.sin(ypath))*hw
  return l0,w,kya
 def road(y,w):
  ix=x<=max(span,100)
  return min((y-w+wr)[ix].min(),(wl-y-w)[ix].min()), min((y-w-r)[ix].min(),(l-y-w)[ix].min())
 def conflicts(y,l0,w,peers,expected=None):
  worst=[]; late=0
  for k0 in range(180):
   dt=k0/60
   dtc=dt+age
   for acc in (-1.,0.,1.):
    ds=v*dtc+0.5*acc*dt*dt
    if ds>x[-1]:continue
    yc,np_l,np_w=[np.interp(ds,x,a) for a in (y,l0,w)]
    for i,cs,ct,cv,cy,cl,cw,cyaw in peers:
     clp=abs(math.cos(cyaw))*cl+abs(math.sin(cyaw))*cw
     cwp=abs(math.cos(cyaw))*cw+abs(math.sin(cyaw))*cl
     # Normal same-time swept safety margin, never borrowed from the new line.
     lon=abs(cs+cv*dtc-ds)-clp-np_l-10.-dtc*dtc
     lat=abs(ct+cy*dtc-yc)-cwp-np_w-1.-dtc*dtc
     if lon>=0 or lat>=0:continue
     if expected is not None:
      y0,l1,w1=expected
      yr,nl,nw=[np.interp(ds,x,a) for a in (y0,l1,w1)]
      lon0=abs(cs+cv*dtc-ds)-clp-nl-10.-dtc*dtc
      lat0=abs(ct+cy*dtc-yr)-cwp-nw-1.-dtc*dtc
      # Shared exact prefix: may remain in an inherited conservative
      # box while the underlying physical occupancy stays disjoint.
      if dt<reaction+age and lon+10.>0.30 and max(lon,lat)>=max(lon0,lat0)-1e-10:
       continue
     worst.append((i,round(dt,3),round(ds,3),round(lon,3),round(lat,3)))
  return next(iter(worst),None)
 return paths,footprint,road,conflicts,cars

FIXTURE = Path(__file__).parent / 'fixtures/gt3_held_corridor_witness.json'

def read_fixture():
 d=json.loads(FIXTURE.read_text())
 keys=('controller_tick','station_m','t_m','speed_mps','offset_m','yaw_rad',
       'half_length_m','half_width_m','reaction_s','age_s','transition_m')
 return (*[d[k] for k in keys],np.array(d['frames']),d['cars'])

class HeldCorridorTests(unittest.TestCase):
 def test_measured_stale_offset_fails_and_relative_curve_fits(self):
  paths, size, road, _, _ = solve(read_fixture())
  old=paths['existing']; new=paths['corridor_relative']
  self.assertEqual(old[0],new[0])
  self.assertLess(road(old,size(old)[1])[1],-0.5)
  self.assertGreater(road(new,size(new)[1])[0],2.5)

 def test_relative_geometry_does_not_override_a_competing_observed_peer(self):
  paths,size,_,sweep,peers=solve(read_fixture())
  old=paths['existing']; new=paths['corridor_relative']
  oldl,oldw,_=size(old)
  l,w,_=size(new)
  base=(old,oldl,oldw)
  hit=sweep(new,l,w,peers,base)
  self.assertEqual(hit[0],14)
  self.assertAlmostEqual(hit[1],0.367,places=3)
  self.assertIsNone(sweep(new,l,w,[c for c in peers if c[0]!=14],base))

 def test_late_arm_cannot_create_reserved_room_in_reaction_interval(self):
  data=read_fixture()
  paths,size,_,sweep,peers=solve(data)
  old=paths["existing"]; new=paths["corridor_relative"]
  oldl,oldw,_=size(old); l,w,_=size(new)
  i,t,ds,lon,lat=sweep(new,l,w,peers,(old,oldl,oldw))
  self.assertEqual(i,14)
  reaction=data[8]+data[9]
  # No promised advance in the observation delay. Even granting the
  # full sampled instantaneous lateral envelope after that response,
  # the initial blocked state cannot gain the missing buffer in time.
  active=max(0., t-reaction)
  max_lat=data[-2][data[-2][:,0]<=ds,8].max()
  self.assertLess(0.5*max_lat*active*active,-lat)
  self.assertLess(0.5*9.81*t*t,-lon)
  # At the native witness the observed centre motion is already toward
  # this peer, so the optimistic increments are not additive to a
  # favourable lateral drift. A real earlier locked path is needed.

if __name__=='__main__':
 unittest.main()
