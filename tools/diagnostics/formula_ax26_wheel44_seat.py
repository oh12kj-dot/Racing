"""Static AX26 seat contact for wheel44 candidate; local support adjustment only."""
from formula_ax26_seat_support import *

def support(v,tri,rows,cols,axis):
 g=TriangleHash(tri if axis==2 else tri[:,:,[1,2,0]],3);b=TriangleHash(tri)
 def fn(a,c):
  rays=[g.vertical_hits(a+da,c+dc) for da in (-.15,0,.15) for dc in (-.15,0,.15)];rr=[r.min() for r in rays if len(r)];h=min(rr) if rr else np.nan
  return (a,c,h-.12) if axis==2 else (h-.12,a,c)
 _,t=patch_grid(rows,cols,fn);p,i=np.unique(t.reshape(-1,3),axis=0,return_inverse=True);i=i.reshape(-1,3);off=np.zeros(len(p))
 for iteration in range(8):
  q=p.copy();q[:,axis]-=off;t=q[i];pa=b.intersection_pairs(t)
  if not len(pa):break
  off[np.unique(i[pa[:,0]])]+=.12
 nearp=v[np.all(v>=t.min((0,1))-2,1)&np.all(v<=t.max((0,1))+2,1)];d=point_surface_dist(nearp,t);close=nearp[d<=.3];print('axis',axis,'body pairs',len(pa),'near',len(close),'bounds',close.min(0) if len(close) else None,close.max(0) if len(close) else None,'min',d.min(),'max local relief',off.max(),flush=True)
 return dict(triangles=t.tolist(),skin_pairs=len(pa),contact_points_0_3=len(close),contact_min_cm=float(d.min()),contact_bounds_cm=[close.min(0).tolist(),close.max(0).tolist()] if len(close) else [],max_local_relief_cm=float(off.max()))
def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);pr=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands'];H,ps,_=pose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,));v=deform_skin(m,ps);t=v[m.triangles];out={'cushion':support(v,t,np.arange(29.,57.,.5),np.arange(-12.,12.1,.5),2),'back':support(v,t,np.arange(-10.,10.1,.5),np.arange(25.,44.1,.5),0),'limits':'support face only; backing, restraints and native full proof pending'};(p/'formula-ax26-wheel44-seat.json').write_text(json.dumps(out,indent=2),encoding='utf8')
if __name__=='__main__':main()
