import camcheck as c
from math import *
import numpy as np
g=c.m;im=c.photo;yl=np.arange(425,490,5)
ys=np.array([325,339,352,366,379,393,408,425,434])
from pathlib import Path
import json
old_data=json.load(open(Path(r'C:\Users\oh12k\racing-sol-road-metrology\whole-r8\camaro_mouth_static_sweep_result.json')))
ax=g.camera((1000,0,105),(400,295),2830,mirror=True)
truthax=np.array(old_data['photo_row_seam_y_left_right'])
ua=[];va=[];local=[]
for a in np.arange(1440)*2*pi/1440:
 x,y=cos(a),sin(a);p=.24;k=(abs(x)**(2/p)+abs(y)**(2/p))**(-p/2);x*=k;y*=k;u=.651*x*(.924+.076*y+.055*exp(-((y+.35)/.75)**2));v=.414+.277*y
 ua.append(u);va.append(v);local.append(g.skin(g.NOSE,u,v,True))
ua,va,local=np.array(ua),np.array(va),np.array(local)
def crossings(arr,y):
 a=arr;b=np.roll(a,1,0); mask=((a[:,1]<=y)&(y<b[:,1])) | ((b[:,1]<=y)&(y<a[:,1]));a=a[mask];b=b[mask];t=a[:,0]+(y-a[:,1])*(b[:,0]-a[:,0])/(b[:,1]-a[:,1]);return [min(t),max(t)]
for d in [0,2.45,2.65]:
 # Gate horizontally inside corner duct, vertically below the mail opening. C1 at all limits.
 ease=np.vectorize(g.ease)
 gain=ease((abs(ua)-.38)/.19)*ease((.714-abs(ua))/.082)*ease((va-.107)/.17)*ease((.716-va)/.12)
 mod=local.copy();mod[:,0]+=d*gain
 h=np.array([c.ram(p) for p in mod]);a=np.array([ax(p) for p in mod])
 obs=c.marks[:,0];res=np.array([crossings(h,y)[1] for y in c.ys])-obs
 aa=np.array([crossings(a,y) for y in ys])-truthax[:,1:]
 print(d,'ax', np.mean(aa**2)**.5,'oblique14',np.mean(res**2)**.5,'odd/even',np.mean(res[::2]**2)**.5,np.mean(res[1::2]**2)**.5,'res',res.round(1))

