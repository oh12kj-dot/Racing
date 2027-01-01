"""Offline AX26 measured cockpit clearance candidate (visual only).
Derives a bounded lateral free volume from actual V17 posed skin in XZ, then
retessellates only affected original inner rail/pod/nose triangles. No runtime.
"""
from formula_ax26_adult_candidate import *
from scipy.ndimage import maximum_filter
from scipy.spatial import cKDTree
def rounded_key(t):
 return tuple(sorted(tuple(np.rint(v*1000).astype(int)) for v in t))
def grid_for(t):
 # Project actual body against the lateral Y axis. 1cm grid + 2cm
 # maximum-filter guards against a triangle crossing between sample points.
 x=np.arange(-28.,76.);z=np.arange(15.,70.);g=TriangleHash(t[:,:,[0,2,1]],3)
 env=np.zeros((len(x),len(z)))
 for i,a in enumerate(x):
  for j,b in enumerate(z):
   h=g.vertical_hits(a,b)
   if len(h):env[i,j]=max(abs(h))
 env=maximum_filter(env,size=5);env=np.where(env>0,env+.65,0)
 return x,z,env
def need(a,x,z,env):
 i=np.clip(a[...,0]-x[0],0,len(x)-1-1e-10);j=np.clip(a[...,2]-z[0],0,len(z)-1-1e-10);i0=np.floor(i).astype(int);j0=np.floor(j).astype(int);u=i-i0;v=j-j0
 val=(1-u)*(1-v)*env[i0,j0]+u*(1-v)*env[i0+1,j0]+(1-u)*v*env[i0,j0+1]+u*v*env[i0+1,j0+1]
 ok=(a[...,0]>=x[0])&(a[...,0]<=x[-1])&(a[...,2]>=z[0])&(a[...,2]<=z[-1])
 return val*ok
def split(t,edge=3.):
 a,b,c=t
 if max(np.linalg.norm(a-b),np.linalg.norm(b-c),np.linalg.norm(c-a))<=edge:return [t]
 ab=(a+b)/2;bc=(b+c)/2;ca=(c+a)/2
 return sum([split(np.array(q),edge) for q in [(a,ab,ca),(ab,b,bc),(ca,bc,c),(ab,bc,ca)]],[])
def change(t,x,z,env,label,limit=None):
 out=[];maxmove=0.;moved=0;outermove=0.
 for a in t:
  lo=a.min(0);hi=a.max(0)
  # Skip triangles outside exact projected region, or already wholly outside
  # maximum body envelope in this local range.
  xi0=max(0,int(np.floor(lo[0]-x[0])));xi1=min(len(x),int(np.ceil(hi[0]-x[0]))+1);zi0=max(0,int(np.floor(lo[2]-z[0])));zi1=min(len(z),int(np.ceil(hi[2]-z[0]))+1)
  if xi0>=xi1 or zi0>=zi1 or np.min(abs(a[:,1]))>=env[xi0:xi1,zi0:zi1].max() or (label=='nose' and lo[0]>=70.):out.append(a);continue
  for q in split(a):
   w=need(q,x,z,env)
   if limit is not None:w=np.minimum(w,np.array([limit(a) if v>abs(a[1]) else v for a,v in zip(q,w)]))
   if label=='nose':w=np.where((q[:,0]<70)&(abs(q[:,1])>1.),w,0)
   dy=np.maximum(0,w-abs(q[:,1]));b=q.copy();b[:,1]+=np.where(q[:,1]<0,-1,1)*dy
   if np.any(dy):
    moved+=1;maxmove=max(maxmove,float(dy.max()));outermove=max(outermove,float(np.max(np.where(abs(q[:,1])>30,dy,0))))
   out.append(b)
 return np.asarray(out),dict(moved_triangles=moved,max_lateral_cm=maxmove,outer_above_30cm_move=outermove)
def aperture():
 X=47.;th=np.arange(32)*2*np.pi/32;rd=lambda t:np.sign(t)*abs(t)**.55;out=np.column_stack([np.full(32,X),24*rd(np.cos(th)),27+19*rd(np.sin(th))]);Y,z0,z1=19.5,19.3,45.1;C=np.array([X,0,(z0+z1)/2]);d=out-C;ty=np.divide(Y,abs(d[:,1]),out=np.full(32,np.inf),where=abs(d[:,1])>1e-9);tz=np.divide((z1-z0)/2,abs(d[:,2]),out=np.full(32,np.inf),where=abs(d[:,2])>1e-9);t=np.minimum(np.minimum(ty,tz),1-.8/np.linalg.norm(d,axis=1));inner=C+d*t[:,None]
 return np.array([q for j in range(32) for q in ((out[j],out[(j+1)%32],inner[j]),(inner[j],out[(j+1)%32],inner[(j+1)%32]))])
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);proof=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands'];_,parts=load_export(p/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin');geo=parts[1];H,ps,metrics=pose(m,proof);tri=deform_skin(m,ps)[m.triangles];x,z,env=grid_for(tri);shapes=source_shapes();matched={};tree=cKDTree(geo.mean(1));excluded=set();corrected=[]
 for name in ('rail','upperpod','lowerpod','nose','belt'):
  source=shapes[name];dist,near=tree.query(source.mean(1),k=4);ids=[]
  for t,ds,row in zip(source,dist,near):
   for delta,i in zip(ds,row):
    if delta>.003:break
    if np.linalg.norm(t[:,None,:]-geo[i][None,:,:],axis=2).min(1).max()<.003:ids.append(int(i));break
  # Include any source-surface triangle subdivided differently in
  # the actual generated mesh; no unrelated geometry is selected.
  sh=TriangleHash(source,5);slo=source.min((0,1))-.003;shi=source.max((0,1))+.003
  candidates=np.flatnonzero(np.all(geo.min(1)>=slo,1)&np.all(geo.max(1)<=shi,1))
  known=set(ids)
  for i in candidates:
   if i in known or i in excluded:continue
   t=geo[i];local=sh.query(t.min(0)-.003,t.max(0)+.003)
   if len(local) and np.max(point_surface_dist(t,source[local]))<.003:ids.append(int(i))
  excluded.update(ids);matched[name]=len(set(ids));print(name,'matched original',matched[name],len(source),flush=True)
  if name=='belt':continue
  base=geo[np.array(sorted(set(ids)),int)]
  if name=='nose':
   cap=np.all(abs(base[:,:,0]-47)<.002,axis=1);base=base[~cap]
   ring=aperture();print('aperture cross',len(TriangleHash(ring).intersection_pairs(tri)),flush=True);corrected.append(ring)
  out,stats=change(base,x,z,env,name);hit=len(TriangleHash(out).intersection_pairs(tri));print(name,'corrected crossings',hit,stats,flush=True);corrected.append(out)
 remain=geo[np.array(sorted(set(range(len(geo)))-excluded),int)];rhit=TriangleHash(remain).intersection_pairs(tri);print('untouched actual crossings',len(rhit),flush=True)
 if len(rhit):print('remain classify',classify(remain,rhit,shapes),flush=True)
 result=np.concatenate([remain,*corrected]);pairs=TriangleHash(result,5).intersection_pairs(tri);print('total hard candidate intersections',len(pairs),flush=True)
 with (p/'formula-ax26-cabin-envelope-surface-matched.json').open('x',encoding='utf8') as w:json.dump(dict(x=x.tolist(),z=z.tolist(),half_width_cm=env.tolist(),matched=matched,hard_crossings=len(pairs),untouched_crossings=len(rhit),limitations='neutral pose only, excludes original seat/harness replaced later; candidate source not actual runtime',),w)
if __name__=='__main__':main()
