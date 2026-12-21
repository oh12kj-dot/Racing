from pathlib import Path
import numpy as np,sys
from math import *
sys.path.insert(0,str(Path('mc-wheel-occlusion/tools').resolve()));import audit_mc20_near_arch as G
for q in (135.,-135.):
 front=q>0;r=G.ty(q);yawmax=.5 if front else 0.;w=(12.25 if front else 15.25)+.05
 centre=84.05 if front else 82.45
 for new in (False,True):
  faces=[]; labels=[]
  for x in np.arange(q-44.,q+44.01,.25):
   for v in (0,.01,.02,.04,.06,.08,.13,.20,.30,.45):
    faces.append(G.wall(x,v,new));labels.append(0)
   X,Y,Z=G.wall(x,0.,new)
   if abs(x-q)<=r+5.15:
    for t in np.linspace(0,1,25): faces.append((X,G.lerp(Y,-62.9,t),Z+1.02*G.ease(t)));labels.append(1)
  a=np.asarray(faces);labels=np.asarray(labels);x=a[:,0]-q;y=a[:,1]+centre
  for dz in (0.,1.5,3.0):
   worst=np.full(2,np.inf);where=[None,None];total=0
   for steer in np.linspace(-yawmax,yawmax,41 if front else 1):
    xx=cos(steer)*x+sin(steer)*y;yy=-sin(steer)*x+cos(steer)*y;zz=a[:,2]-r-dz
    rr=(xx**2+zz**2)**.5; inner=rr-r;lat=abs(yy)-w
    # Distance to a conservative square-shoulder finite tyre cylinder, outside positive.
    d=np.minimum(np.maximum(inner,lat),0.)+np.sqrt(np.maximum(inner,0.)**2+np.maximum(lat,0.)**2)
    for el in (0,1):
     z=np.where(labels==el,d,np.inf);j=np.argmin(z)
     if z[j]<worst[el]:worst[el]=z[j];where[el]=(round(steer,2),[round(float(t),2) for t in a[j]])
    total+=int(np.sum(d<-.05))
   print(('F' if front else 'R'),('new' if new else 'old'),'bump',dz,'min paint/return',np.round(worst,2),'locations',where,'inside',total)
