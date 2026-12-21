from pathlib import Path
import sys, numpy as np
from scipy.optimize import least_squares
from math import *
sys.path.insert(0,str(Path('cam-lamp/tools').resolve()));import audit_camaro_zl1_fascia as F
A=F.camera((1000,0,105),(400,295),2830,mirror=True);H=F.camera((493.1782348769,-927.1835691961,49.9900408122),(532.8613905881,414.689905903),2225.2054994958,-.9243423355*pi/180)
def p(uv,cam):return np.array(cam(F.skin(F.NOSE,*uv,True)))
old=np.array(list(F.rims(0,True)));op=np.array([p(uv,A) for uv in old])
# Contour order: outboard upper corner -> inner upper and tapered shoe,
# then lower shoulder and outboard upward leg. One photo for shaping.
ax=np.array([(88,245),(93,241),(110,241.5),(135,243),(160,244.5),(185,246),(211,247),(220,252),(226,262),(225,272),(211,276),(197,279),(169,287),(154,288),(135,286),(113,283),(102,279),(95,272),(91,260)],float)
# Same car, second low oblique. Angular error/edge RMS only after locking fit.
hq=np.array([(120.8,380),(134,378.2),(151,376.1),(169,374),(188,372),(204,370.7),(214,370.3),(216,372.5),(213.5,376),(208.5,382.4),(205,388),(200,393),(195,396),(179,399),(165,401.2),(151,402),(137,400),(124,397.1),(121.2,396)])
def shape(xlo,ylo,xhi,yhi):
 def reg(t): return np.array([xlo,ylo])+(t-ax.min(0))/(ax.max(0)-ax.min(0))*np.array([xhi-xlo,yhi-ylo])
 target=reg(ax);ks=[]
 for t in target:
  uv=least_squares(lambda xy:p(xy,A)-t,[-.78,.88],bounds=([-.993,.721],[-.547,.995])).x
  ks.append(uv)
 return np.array(ks)
def dense(pts):
 return np.concatenate([x+(y-x)*np.arange(31)[:,None]/31 for x,y in zip(pts,np.roll(pts,-1,axis=0))])
def metrics(q,w):
 lo=q.min(0);hi=q.max(0);l=w.min(0);h=w.max(0);qc=(q-lo)/(hi-lo)*(h-l)+l
 nearest=lambda t,s:np.min(np.linalg.norm(t[:,None,:]-s[None,:,:],axis=2),axis=1)
 err=nearest(w,q);shapeerr=nearest(w,qc)
 return [round(float((err**2).mean()**.5),2),round(float((shapeerr**2).mean()**.5),2),np.round(lo,1).tolist(),np.round(hi,1).tolist()]
def slope(q,t0=.2,t1=.8):
 x0,x1=q.min(0)[0],q.max(0)[0];xs=np.linspace(x0+(x1-x0)*t0,x0+(x1-x0)*t1,12);ys=[]
 for x in xs:
  y=[];a=q;b=np.roll(q,1,axis=0);mask=(a[:,0]-x)*(b[:,0]-x)<0
  a,b=a[mask],b[mask];t=(x-a[:,0])/(b[:,0]-a[:,0]);ys.append(min(a[:,1]+t*(b[:,1]-a[:,1])))
 return round(float(degrees(atan(np.polyfit(xs,ys,1)[0]))),2)
for bounds in [None,(91,250,213,295),(90,249,215,291),(89,245,216,290),(89,245,219,291)]:
 kk=old if not bounds else dense(shape(*bounds));ap=np.array([p(uv,A) for uv in kk]);hp=np.array([p(uv,H) for uv in kk])
 print(bounds, 'front',metrics(ap,ax),'slope',slope(ap),'oblique',metrics(hp,hq),'slope',slope(hp))
