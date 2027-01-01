"""Continuous length-preserving local regrasp corridor, independent of steer.
Use actual source wheel transforms for recorded sample frames. Only evaluate
after endpoint has passed. Opposite grip is immutable; moving fingers open
towards neutral anatomical FK while palm moves along a rim-angle arc.
"""
from gt3_v20_regrasp_endpoint import *
from road_palm_constrained_fit import closest_surface
from scipy.spatial.transform import Slerp
def slerp(A,B,t):return Slerp([0.,1.],Rotation.from_matrix(np.stack([A,B])))([t]).as_matrix()[0]
def ease(t):return t*t*(3.-2*t)
def nearest_lift(S,local,side):
 v=skin_subset(m,S.vid[side,'palm'],local);near=S.hash.query(v.min(0)-2.,v.max(0)+2.);g,d=closest_surface(v,S.wheel[near]);return -unit(d)
def local_path(S,A,B,side,u):
 if u<=0:return A
 if u>=1:return B
 z=ease(u);n='hand_'+side;HA,WA=A[n];HB,WB=B[n];H=slerp(HA,HB,z);rA=np.linalg.norm(WA[1:]);rB=np.linalg.norm(WB[1:]);a=np.arctan2(WA[2],WA[1]);b=np.arctan2(WB[2],WB[1]);d=(b-a+np.pi)%(2*np.pi)-np.pi;theta=a+z*d;r0=(1-z)*rA+z*rB
 W=np.array([(1-z)*WA[0]+z*WB[0],r0*np.cos(theta),r0*np.sin(theta)])
 # One human-like release arc; separation measured from actual palms.
 # No hand length change, no hidden steering action.
 arch=np.sin(np.pi*u)**2;lift=1.5*arch;normal=unit((1-z)*nearest_lift(S,A,side)+z*nearest_lift(S,B,side));W+=lift*normal
 opened=.22*arch;out={n:(H,W)}
 for label in ('little','ring','middle','index','thumb'):
  chain=S.groups[side][label];root=H@((1-z)*HA.T@(A[chain[0]][1]-WA)+z*HB.T@(B[chain[0]][1]-WB))+W
  prev=None
  for name in chain:
   R=H@slerp(slerp(HA.T@A[name][0],HB.T@B[name][0],z),np.eye(3),opened)
   if prev is not None:root=prevP+prevR@(r[name]-r[prev])
   out[name]=(R,root);prev=name;prevP=root;prevR=R
 return out
def check_local(S,A,B,side):
 out=[]
 for t in np.linspace(0.,1.,13):
  P=local_path(S,A,B,side,float(t));stats=S.stats(P,side);score=S.score(stats);chain_errors=[]
  for label in ('little','ring','middle','index','thumb'):
   seq=S.groups[side][label]
   for a,b in zip(seq,seq[1:]):chain_errors.append(abs(np.linalg.norm(P[b][1]-P[a][1])-np.linalg.norm(r[b]-r[a])))
  rec=dict(t=float(t),wheel_crossings=stats['wheel_crossings'],self_crossings=stats['self'],contacts={k:float(v['min_gap_cm']) for k,v in stats['contacts'].items()},max_bone_length_error_cm=max(chain_errors),contact_score=list(score))
  out.append(rec)
 return out
# A native-control sequence must be supplied for combined body proof; no
# interpolation over unknown timing and no arbitrary endpoint adoption.
