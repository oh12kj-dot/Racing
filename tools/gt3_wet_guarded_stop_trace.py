import sys,ast,math
from pathlib import Path
import numpy as np
for line in Path(sys.argv[1]).read_text(encoding='utf8').splitlines():
 if not line.startswith('wet_tube,'):continue
 q=line.split(',',15)
 if q[2]!='23':continue
 _,_,_,st,t,v,_,yaw,hl,hw,react,age,*_=q
 s,t,v,yaw,hl,hw,react,age=map(float,(st,t,v,yaw,hl,hw,react,age))
 f,c=q[15].split('],[',1); fr=np.array(ast.literal_eval(f+']')); peers=ast.literal_eval('['+c)
 x,raw,wr,wl,r,l,k,vprof,lat,available=fr.T
 y=raw+t-raw[0]; dy=np.gradient(y,x); yp=np.arctan2(dy,1-k*y);curv=(k+np.gradient(yp,x))/np.sqrt((1-k*y)**2+dy**2)
 leng=hl*np.abs(np.cos(yp))+hw*np.abs(np.sin(yp));width=np.maximum(hl*np.abs(np.sin(yp))+hw*np.abs(np.cos(yp)),hl*abs(math.sin(yaw))+hw*abs(math.cos(yaw)))
 bad=np.flatnonzero(np.minimum(y-width-r,l-y-width)<0)
 lim=float(x[bad[0]]) if len(bad) else float('inf'); d=age*v; w=v; failure=None; req=(v*v)/(2*max(1.0,lim-v*(react+age)-1.0)); req=min(req,9.81)
 for i in range(900):
  dt=i/60
  if d>min(lim,x[-1]) or w<.01:break
  y0,h,z,k0,a,g=[float(np.interp(d,x,x1)) for x1 in (y,leng,width,curv,available,lat)]
  if not failure and w*w*abs(k0)>g:failure=('grip',round(dt,2))
  for id,ds,py,pv,vy,ph,pw,ang in peers:
   h1=ph*abs(math.cos(ang))+pw*abs(math.sin(ang));w1=pw*abs(math.cos(ang))+ph*abs(math.sin(ang));u=(age+dt)**2
   if not failure and abs(ds+pv*(age+dt)-d)<h+h1+u and abs(py+vy*(age+dt)-y0)<w1+z+u:failure=('peer',id,round(dt,2))
  old=w;w=max(0.,w-(0. if dt<react+age else min(req,a))/60.);d+=(w+old)/120.
 print(q[1],s,round(v*3.6,1),lim,'stop' if w<.01 else 'cross',round(d,2),round(w*3.6,1),round(req,2),failure)


