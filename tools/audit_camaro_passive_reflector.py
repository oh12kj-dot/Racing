"""Physical witness for stock round plug vs same-VIN MY24 passive inboard optical bay.
No image brightness fit and no native render. Aperture registration is fixed for both."""
from pathlib import Path
import sys,re
import numpy as np
import audit_camaro_optic_press as m
src=Path(__file__).resolve().parents[1]/'ue/Source/RaceSpectator'
header=(src/'RoadCamaroLampPress.inl').read_text()
main=(src/'RoadGmArt.h').read_text()
block=header.split('CamaroReflectorBay[4] = {')[1].split('};')[0]
bay=np.array([[float(a),float(b)] for a,b in re.findall(r'{([-+.0-9]+),([-+.0-9]+)}',block)])
assert 'CamaroInboardReflector(Seat)' in main and bay.shape==(4,2)
def seat(p,side,depth):return m.actual(m.seat(p,side),side,depth)
def mesh(side):
 r=[]
 for i in range(13):
  row=[]
  for j,(v,d) in enumerate(zip([0.,.15,.65,1.],[1.41,1.86,2.06,1.29])):
   u=i/12
   q=(1-v)*((1-u)*bay[0]+u*bay[1])+v*((1-u)*bay[3]+u*bay[2])
   row.append(seat(q,side,d-(.32 if i%2 and j in (1,2) else 0)))
  r.append(row)
 return np.array(r)
def caps(side):
 # Mirrors the actual Bumper::Inner and 80 matched end-sheet corner rays.
 cu,cv=side*.780,.8765
 lo,hi=(-1.,-.545) if side<0 else (.545,1.)
 aa=[np.arctan2(1-cv,hi-cu),np.arctan2(1-cv,lo-cu),np.arctan2(.720-cv,lo-cu)+2*np.pi,np.arctan2(.720-cv,hi-cu)+2*np.pi]
 aa.append(aa[0]+2*np.pi)
 bound=[]
 for k in range(80):
  t=aa[k//20]+(aa[k//20+1]-aa[k//20])*((k%20)/20)
  o=np.array([side*np.cos(t)/.2035,np.sin(t)/.1008]);o/=np.linalg.norm(o);bound.append(o*m.rho(o))
 def fan(p,c):return [[c,p[i],p[(i+1)%len(p)]] for i in range(len(p))]
 def join(a,b):return [t for i in range(len(a)) for j in [(i+1)%len(a)] for t in [[a[i],a[j],b[i]],[b[i],a[j],b[j]]]]
 rim=lambda r,d:np.array([seat(v*r,side,d) for v in bound])
 end=fan(rim(.855,3.2),seat([0,0],side,3.2))+join(rim(.855,3.2),rim(.965,.6))+join(rim(.965,.6),rim(1,0))
 cover=[];last=None
 for j in range(8):
  R=1-j/8;d=.71-.21*(1-R*R)
  # Lens uses period on its own UV chart. Power=1 in current optical opening.
  curve=[]
  for k in range(80):
   t=side*2*np.pi*k/80
   direction=np.array([side*np.cos(t),np.sin(t)]);curve.append(seat(direction*m.rho(direction)*.945*R,side,d))
  if last is not None:cover+=join(last,curve)
  last=curve
 cover+=fan(last,seat([0,0],side,.50))
 return np.array(end), np.array(cover)
def xhit(p,t):
 v0=t[:,0,1:]; a=t[:,1,1:]-v0;b=t[:,2,1:]-v0;q=p[1:]-v0
 det=a[:,0]*b[:,1]-a[:,1]*b[:,0];ok=np.abs(det)>1e-9;det=np.where(ok,det,1.)
 u=(q[:,0]*b[:,1]-q[:,1]*b[:,0])/det;v=(a[:,0]*q[:,1]-a[:,1]*q[:,0])/det
 ok &= (u>=-1e-7)&(v>=-1e-7)&(u+v<=1.0000001)
 out=t[:,0,0]+u*(t[:,1,0]-t[:,0,0])+v*(t[:,2,0]-t[:,0,0])
 assert ok.any()
 return max(out[ok])
def hit_dist(p,d,tri):
 edge1=tri[:,1]-tri[:,0];edge2=tri[:,2]-tri[:,0]
 h=np.cross(np.broadcast_to(d,edge2.shape),edge2);det=(edge1*h).sum(1);ok=np.abs(det)>1e-9
 inv=1/np.where(ok,det,1.);r=p-tri[:,0];u=(h*r).sum(1)*inv;q=np.cross(r,edge1); v=(q*d).sum(1)*inv
 t=(edge2*q).sum(1)*inv
 return t[ok&(u>=-1e-8)&(v>=-1e-8)&(u+v<1.00000001)&(t>.001)]
def proj(pts,camera,marks):
 signed=m.emit(True,-1)[0]; hull=m.project(m.dense(signed,True),camera);r=m.project(pts,camera)
 return (r-hull.min(0))/(hull.max(0)-hull.min(0))*(marks.max(0)-marks.min(0))+marks.min(0)
def run():
 for side in (-1,1):
  end,cover=caps(side); bay3=mesh(side); dz=[];dc=[]
  for a,b in zip(bay3,bay3[1:]):
   for j in range(3):
    for tri in [(a[j],b[j],b[j+1]),(a[j],b[j+1],a[j+1])]:
     A,B,C=tri
     for u,v in [(0,0),(1,0),(0,1),(.333333,.333333),(.5,.5),(.5,0),(0,.5)]:
      P=A*(1-u-v)+B*u+C*v
      dz.append(P[0]-xhit(P,end));dc.append(xhit(P,cover)-P[0])
  print('side',side,'sampled painted-cap/clear-cover clearance cm',round(min(dz),3),round(min(dc),3))
  assert min(dz)>.06 and min(dc)>.06
  for tag,cam in [('near-axis',np.array([1000.,0.,105.])),('low forequarter',np.array([493.1782348769,927.1835691961*side,49.9900408122]))]:
   ok=0;total=0;through=0
   for a,b in zip(bay3,bay3[1:]):
    for j in range(3):
     for tri in [(a[j],b[j],b[j+1]),(a[j],b[j+1],a[j+1])]:
      p=np.mean(tri,axis=0);d=cam-p;d/=np.linalg.norm(d)
      ok+=not bool(len(hit_dist(p,d,end)));through+=bool(len(hit_dist(p,d,cover)));total+=1
   print('own return/cap unobstructed native-geometry triangle-centre rays',tag,ok,'/',total,'cross clear cover',through)
   assert ok>=.9*total and through>=.9*total
 old_c=seat([-.577,.051],-1,1.77)
 # Conservative 22-longitude ellipsoid only as surface-envelope witness for old Oval.
 pts=np.array([old_c+[.57*np.cos(t)*np.cos(phi),2.36*np.sin(t)*np.cos(phi),1.16*np.sin(phi)] for t in np.linspace(0,2*np.pi,89) for phi in np.linspace(-np.pi/2,np.pi/2,19)])
 plate=mesh(-1).reshape(-1,3)
 for name,cam,out in [('front',m.A,m.ax),('low-quarter',m.H,m.hq)]:
  for tag,q in [('old',pts),('new',plate)]:
   p=proj(q,cam,out);print(name,tag,'projected carrier bounds',np.round(p.min(0),1),np.round(p.max(0),1),'span',np.round(np.ptp(p,axis=0),1))
   span=np.ptp(p,axis=0)
   if name=='front':
    target=np.array([44.5,15.7]); err=np.abs(span-target)
    if tag=='old': assert err[0]>20
    else: assert max(err)<1.
   elif tag=='new':
    # Withheld bright inboard patch is only a visible SUBREGION, not the whole carrier.
    # Do not impute the boundary of a dark reflector from one highlight.
    for point in [[144.,383.],[154.,384.]]:
     assert np.all(point>=p.min(0)) and np.all(point<=p.max(0))
if __name__=='__main__':run()
