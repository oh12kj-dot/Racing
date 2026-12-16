import argparse, ast, math, sys
from pathlib import Path
import numpy as np

def load(line):
 a=line.split(',',16); f,c=a[-1].split('],[',1)
 return list(map(float,a[1:-1])), np.array(ast.literal_eval(f+']')), ast.literal_eval('['+c)

def compare(vals, fr, cars):
 tick,s,v,t,yaw,opp,q0,qo,L,release,R,reaction,age,hl,hw=vals
 x,ref,k,wl,wr,r,l,vlim,grip=fr.T
 base_error=t-ref[0]-q0
 y0=ref+q0+base_error
 width0=hw*abs(math.cos(yaw))+hl*abs(math.sin(yaw))
 def ease(u):
  u=np.clip(u,0.,1.);return u**3*(10+u*(-15+6*u))
 def dims(y):
  d=np.gradient(y,x,edge_order=2)
  a=np.arctan2(d,1-k*y)
  kc=(k+np.gradient(a,x,edge_order=2))/np.hypot(1-k*y,d)
  length=hl*abs(np.cos(a))+hw*abs(np.sin(a))
  width=np.maximum(width0,hw*abs(np.cos(a))+hl*abs(np.sin(a)))
  return length,width,kc
 def geometry(y,end):
  le,wi,cu=dims(y); seen=x<=end
  paint=np.minimum(y-wi-r,l-y-wi)
  return float(paint[seen].min()), float(x[np.where(seen)[0][paint[seen].argmin()]]),float((vlim[seen]**2*np.abs(cu[seen])/grip[seen]).max())
 def dynamic(y,end,br):
  le,wi,cu=dims(y)
  for step in range(1200):
   dt=step/60; shift=max(0.,dt-reaction-age); px=v*(age+dt)-.5*br*shift**2; speed=v-br*shift
   if px>=end or speed<0:return ('terminal',round(dt,3),round(px,3),round(speed,3))
   yc,le1,wi1,kc,rd,ld,gr=(np.interp(px,x,data) for data in (y,le,wi,cu,r,l,grip))
   if not rd+wi1<=yc<=ld-wi1:return ('paint',round(dt,3),round(px,3))
   if speed*speed*abs(kc)>gr:return ('grip',round(dt,3),round(px,3))
   for i,cs,ct,cv,ctv,ch,cw,cy in cars:
    a=dt+age
    lx=abs(cs+cv*a-px)-le1-(ch*abs(math.cos(cy))+cw*abs(math.sin(cy)))
    ly=abs(ct+ctv*a-yc)-wi1-(cw*abs(math.cos(cy))+ch*abs(math.sin(cy)))
    if lx<a*a and ly<a*a:return ('peer',i,round(dt,3),round(px,3),round(lx-a*a,3),round(ly-a*a,3))
  return ('not terminal',)
 print('state', vals, 'peers',cars)
 for label,q,ret in [('stock hold',q0,False),('original attack',qo,False),('same-side return',qo,True),('partial side hold',q0+.5*(qo-q0),False),('partial side and return',q0+.5*(qo-q0),True),('other side and return',q0-(qo-q0),True)]:
  y=y0+(q-q0)*ease(x/L)
  if ret:y+=(q0-q)*ease((x-L)/R)
  end=release
  print(label, 'paint/profile-grip',tuple(round(a,3) for a in geometry(y,end)), 'fixed demand',[(br,dynamic(y,end,br)) for br in (0.,2.,4.,6.,8.)])

if __name__=='__main__':
 p=argparse.ArgumentParser()
 p.add_argument('file');p.add_argument('--station',type=float,default=1638.486)
 args=p.parse_args()
 lines=[load(l) for l in Path(args.file).read_text(encoding='utf8').splitlines() if l.startswith('contract,')]
 if not lines:sys.exit('no contract lines')
 compare(*min(lines,key=lambda r:abs(r[0][1]-args.station)))

