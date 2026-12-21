import cam_lamp_shape as lf
from scipy.optimize import least_squares
from pathlib import Path
import numpy as np, math
c=np.array([-.78,.8765]);sc=np.array([-.2035,.1008]); bounds=np.array([91.,250,213,295]);R=lf.shape(*bounds);T=(R-c)/sc
def fit(points):
 out=[]
 for t in points:
  f=bounds[:2]+(t-lf.ax.min(0))/(lf.ax.max(0)-lf.ax.min(0))*(bounds[2:]-bounds[:2])
  out.append(least_squares(lambda uv:lf.p(uv,lf.A)-f,c,bounds=([-.993,.721],[-.547,.995])).x)
 return np.asarray(out)
# Real #1 eye's light-guide centreline from the same crop/axis origin. Points
# go from top outer to lower edge, then back up into inner reflector.
drl=np.array([(92.,248.5),(94.,254.5),(96.8,262),(100.8,270.3),(105.,275.3),(115.,278.6),(130.,281.1),(147.,283.1),(157.,283.7),(166.,283.1),(179.,279.5),(190.,275.8),(198.,273.5)])
L=(fit(drl)-c)/sc
def cross(a,b):return a[0]*b[1]-a[1]*b[0]
def ratio(P):
 hits=[]
 for a,b in zip(T,np.roll(T,-1,axis=0)):
  e=b-a;den=cross(P,e)
  if abs(den)<1e-10:continue
  r=cross(a,e)/den;u=cross(a,P)/den
  if 0<=u<=1 and r>0:hits.append(r)
 return min(hits)
print('Guide normalized pre-inset relative radius',np.round([1/ratio(z) for z in L],3))
# Actual optics must stay 7% inside, including half physical light-guide width.
for i,P in enumerate(L):
 r=1/ratio(P);L[i]=P*min(1.,.91/r)
I=(fit(np.array([(133,254.5)]))-c)/sc
rg=(fit(np.array([(181.5,254.8),(191.8,255.8),(195.1,262.4),(181.8,262.)]))-c)/sc
print('L=',L.round(3),'projector',I.round(3),'reflector',rg.round(3))
np.savez('cam_lamp_picks.npz',rim=T,guide=L,projector=I,reflector=rg)
