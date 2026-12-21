"""Frozen hairpin witness: true local velocity and simultaneous world OBBs.
This fixture is kinematic; it is not a replacement for a simulator replay.
"""
from pathlib import Path
import json, sys, math, numpy as np
P=Path(__file__).parent
sys.path.insert(0,str(P.parent/'drive-audit-20261211'))
from compare_data import read,frames
D=read(P.parent/'pass-reach-20261212'/'align3spin-swept1-37.csv')
spec=[json.loads((P.parents[1]/'assets/vehicles'/f'gt3_{c}.spec.json').read_text())['dimensions'] for c in ('crest','flare','ridge','mesa','ion')]
def axes(s):
 a=np.array([np.interp(s,frames[:,0],frames[:,i]) for i in (4,6)])
 a=a/np.linalg.norm(a)
 return np.array([-a[1],a[0]]), a
def state(i,j):
 s,t,h=(D[k][i,j] for k in ('s','t','heading'))
 f,l=axes(s)
 c=np.array([np.interp(s,frames[:,0],frames[:,k]) for k in (1,3)])+t*l
 u=f*math.cos(h)+l*math.sin(h)
 d=spec[(0,1,2,3,4,2)[j%6]]
 return c,u,np.array([d['length']/2,d['width']/2]),f
def ortho(u):
 return np.array([u[1],-u[0]])
def gap(a,b):
 c,u,g,_=a
 d,v,h,_=b
 z=d-c; A=np.stack([u,ortho(u)]); B=np.stack([v,ortho(v)])
 Q=np.concatenate([A,B])
 return max(np.abs(Q@z)-np.abs(Q@A.T)@g-np.abs(Q@B.T)@h)
def rates(i,j):
 return (state(i+1,j)[0]-state(i-1,j)[0])/.1
def project(a,v,t):
 return a[0]+t*v,*a[1:]
def conflict(a,va,b,vb):
 f=a[3]
 if (b[0]-a[0])@f>=0 or va@f>=-.35 or np.linalg.norm(vb)>.25:
  return None
 if (b[0]-a[0])@(va-vb)<=0:
  return None
 for t in np.arange(0.,.801,.025):
  if gap(project(a,va,t),project(b,vb,t))<=.12:return float(t)
 return None
hits=[]
for t in np.arange(278.0,279.601,.05):
 i=np.searchsorted(D['sec'][:,0],t-1e-8)
 a,b=state(i,19),state(i,14)
 va,vb=rates(i,19),rates(i,14)
 pred=conflict(a,va,b,vb)
 if pred is not None: hits.append((D['sec'][i,0],i,pred,float(va@a[3]),gap(a,b)))
assert hits
t,i,pred,along,margin=hits[0]
a,b=state(i,19),state(i,14)
va,vb=rates(i,19),rates(i,14)
speed=np.linalg.norm(va)
# Recorded control delay and available low-speed braking are sensitivity
# parameters in this model, not true measured actuation guarantees.
def stop_progress(dt, delay, decel):
 u=min(max(dt-delay,0),speed/decel)
 return min(dt,delay) + u - .5*decel/speed*u*u
clearance=min(gap(project(a,va,stop_progress(dt,.18,5.0)),project(b,vb,dt)) for dt in np.arange(0,1.5,.01))
assert clearance>.0,(hits[0],clearance)
assert conflict(a,-va,b,vb) is None, 'moving away'
assert conflict(a,va,b,np.array([1.,0.])) is None, 'moving traffic is outside stopped-car rule'
assert conflict(a,np.zeros(2),b,vb) is None, 'no retroactive brake merely because pointing backward'
assert conflict(a,va, (b[0]+a[3]*20,*b[1:]),vb) is None, 'ahead is outside rear rule'
assert conflict(a,va, (b[0]+ortho(a[3])*6,*b[1:]),vb) is None, 'separate lateral path'
print('first t=%.2f, true station velocity %.2fm/s, predicted threatened within %.3fs, body clearance %.3fm; kinematic stop keeps %.3fm' % (t,along,pred,margin,clearance))
print('moving-away, moving-neighbor, stationary-ego, ahead, lateral negative cases passed')


