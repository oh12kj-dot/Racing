"""MY24 ZL1 1LE optics, local projection audit (not a game render).
Axial image scaled to 800x533; fore-quarter to 1042x695. Same unmoved VIN.
Only the axial marked shape is used to infer a physical carrier. Fore-quarter is a
cross-check, not a fully blind car: its gross bounding box informed the older press.
The near-tangent side view can constrain the edge but not authenticate its face.
"""
from pathlib import Path
import re
import numpy as np
from math import pi, atan2, cos, sin, degrees, atan
import audit_camaro_zl1_fascia as F
A=F.camera((1000,0,105),(400,295),2830,mirror=True)
H=F.camera((493.1782348769,-927.1835691961,49.9900408122),(532.8613905881,414.689905903),2225.2054994958,-.9243423355*pi/180)
SIDE=F.camera((-82.2365551136,-570.4542881544,36.4527018051),(367.7188307400,294.8334749185),826.7640751663,.24002159315*pi/180)
ax=np.array([(88,245),(93,241),(110,241.5),(135,243),(160,244.5),(185,246),(211,247),(220,252),(226,262),(225,272),(211,276),(197,279),(169,287),(154,288),(135,286),(113,283),(102,279),(95,272),(91,260)],float)
# Same car, second low oblique. Angular error/edge RMS only after locking fit.
hq=np.array([(120.8,380),(134,378.2),(151,376.1),(169,374),(188,372),(204,370.7),(214,370.3),(216,372.5),(213.5,376),(208.5,382.4),(205,388),(200,393),(195,396),(179,399),(165,401.2),(151,402),(137,400),(124,397.1),(121.2,396)])
drl=np.array([(92.,248.5),(94.,254.5),(96.8,262),(100.8,270.3),(105.,275.3),(115.,278.6),(130.,281.1),(147.,283.1),(157.,283.7),(166.,283.1),(179.,279.5),(190.,275.8),(198.,273.5)])

# The broad lower white signature is independently readable in the low-quarter image.
# Its outer/top leg is occluded in this grazing view and not measured here.
oblique_guide=np.array([(141,393.0),(147,394.5),(153,396.5),(159,398.1),
                        (165,399.2),(171,398.7),(178,397.7),(185,396.9),
                        (191,396.0),(197,394.8),(200,393.5)])
src=Path(__file__).resolve().parents[1]/'ue/Source/RaceSpectator'
data=(src/'RoadCamaroLampPress.inl').read_text(encoding="utf-8"); main=(src/'RoadGmArt.h').read_text(encoding="utf-8")
def knots(name):
 s=data.split('CamaroEye'+name+'[] = {')[1].split('};')[0]
 return np.array([[float(a),float(b)] for a,b in re.findall(r'{([-+.0-9]+),([-+.0-9]+)}',s)])
r=knots('Rim');guide=knots('Guide')
def cross(a,b):return a[0]*b[1]-a[1]*b[0]
def rho(d):
 h=[]
 for a,b in zip(r,np.roll(r,-1,axis=0)):
  e=b-a;v=cross(d,e)
  if abs(v)>1.e-10:
   t=cross(a,e)/v;s=cross(a,d)/v
   if t>0 and -1.e-9<=s<=1.+1.e-9:h.append(t)
 assert h and max(h)-min(h)<.001
 return min(h)
def seat(P,side):
 return np.array([side*(.780+.2035*P[0]),.8765+.1008*P[1]])
def oldshape(P,side,radial):
 u,v=P; a=u*side
 if radial:
  ray=(abs(u)**(2/.7)+abs(v)**(2/.7))**(-.7/2)
  u,v=u*ray,v*ray;a=u*side
 u-=side*.142*(1-v)*.5*a*a
 v=v*(.94+.06*a)-.055*(1-a*a)*(1-v*v)
 return np.array([side*.780+.2035*u,.8765+.1008*(v-side*.270*u)])
def actual(P,side,depth=0):
 p=np.array(F.skin(F.NOSE,*P,True));p[0]-=depth;return p
def emit(new,side):
 cu,cv=side*.780,.8765
 lo,hi=(-1.,-.545) if side<0 else (.545,1.)
 ymin,ymax=.720,1.
 aa=[atan2(ymax-cv,hi-cu),atan2(ymax-cv,lo-cu),atan2(ymin-cv,lo-cu)+2*pi,atan2(ymin-cv,hi-cu)+2*pi]
 aa.append(aa[0]+2*pi)
 uv=[];outer=[]
 for k in range(80):
  t=aa[k//20]+(aa[k//20+1]-aa[k//20])*((k%20)/20)
  d=np.array([cos(t),sin(t)]);o=np.array([side*d[0]/.2035,d[1]/.1008]);o=o/np.linalg.norm(o)
  uv.append(seat(o*rho(o),side) if new else oldshape(d,side,True))
  t=min(((hi if d[0]>0 else lo)-cu)/d[0],((ymax if d[1]>0 else ymin)-cv)/d[1])
  outer.append(np.array([cu,cv])+t*d)
 uv=np.array(uv);outer=np.array(outer)
 pad=min(uv[:,0].min()-lo,hi-uv[:,0].max(),uv[:,1].min()-ymin,ymax-uv[:,1].max());assert pad>.001,pad
 # The rendered annulus between tile and actual lamp must retain one winding throughout.
 last=None;areas=[]
 for t in np.linspace(0,1,13):
  row=(1-t)*outer+t*uv
  if last is not None:
   for l0,l1,p0,p1 in zip(last,np.roll(last,-1,0),row,np.roll(row,-1,0)):
    areas.extend([cross(l1-l0,p0-l0),cross(p1-l1,p0-l1)])
  last=row
 assert min(areas)>0,(min(areas),max(areas))
 return np.array([actual(p,side) for p in uv]),pad
def dense(points,closed):
 end=np.roll(points,-1,0) if closed else points[1:]
 return np.concatenate([x+(y-x)*np.arange(21)[:,None]/20. for x,y in zip(points,end)])
def project(p,cam):return np.array([cam(t) for t in p])
def dist(P,Q):return np.sqrt(np.mean(np.min(np.sum((P[:,None]-Q[None,:])**2,axis=2),axis=1)))
def metrics(p,t):
 lo,hi=p.min(0),p.max(0);norm=(p-lo)/(hi-lo)*(t.max(0)-t.min(0))+t.min(0)
 return float(dist(t,p)),float(dist(t,norm))
def slope(p):
 lo,hi=p[:,0].min(),p[:,0].max();xs=lo+(hi-lo)*np.linspace(.2,.8,11);ys=[]
 for x in xs:
  a=p;b=np.roll(p,-1,0);take=(a[:,0]-x)*(b[:,0]-x)<0
  aa,bb=a[take],b[take];z=(x-aa[:,0])/(bb[:,0]-aa[:,0]);ys.append(min(aa[:,1]+z*(bb[:,1]-aa[:,1])))
 return degrees(atan(np.polyfit(xs,ys,1)[0]))
def check():
 assert '.1008,0.,1.,1}' in main and 'CamaroEyeBoundary(Side*U,V)' in main and 'FColor(47,49,53,174)' in main
 assert min(rho(np.array([cos(t),sin(t)])) for t in np.linspace(0,2*pi,721))>.35
 for g in guide:
  rad=np.linalg.norm(g);assert rad/rho(g/rad)<.911
 out={}
 for new in [False,True]:
  l,pad=emit(new,-1); rr,pad2=emit(new,1)
  cand=dense(l,True);gp=np.array([actual(seat(g,-1),-1,1.15) for g in guide] if new else [actual(oldshape([-u,-.64+.42*u*u],-1,False),-1,1.15) for u in np.linspace(-.74,.79,19)])
  vals=[]
  for k,cam,marks in [('axial',A,ax),('forequarter',H,hq)]:
   q=project(cand,cam);m=metrics(q,marks);vals.extend(m);print(new,k,'abs/shape RMS px',np.round(m,2),'signed eyebrow deg',round(slope(q),2))
  gd=dist(drl,project(dense(gp,False),A));print(new,'guide axial RMS px',round(gd,2),'tile clearance normalized',round(pad,5),round(pad2,5),'grazing side visibility x extent',np.round([min(project(cand,SIDE)[:,0]),max(project(cand,SIDE)[:,0])],2));vals.append(gd)
  oh=dist(oblique_guide,project(dense(gp,False),H))
  print(new,'oblique guide lower visible leg RMS px',round(oh,2));vals.append(oh);out[new]=vals
 assert all(y<x for x,y in zip(out[False],out[True])),out
if __name__=='__main__':check()
