"""Low-density segmented inner liner feasibility, not production geometry.
Uses actual saved control opening and fixed neutral leg cavity. No per-face
outward warping; instead clip overlapping inner faces and create a single
continuous parametric cavity boundary with explicit source-proven outer limit.
"""
from formula_ax26_adult_candidate import *
from formula_ax26_cabin_envelope import split
from scipy.ndimage import maximum_filter
import inspect,copy,collections

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);profiles=json.loads((p/'formula-v17-grip-profiles-0-5-10-15.json').read_text());samples=json.loads((p/'formula-ax26-turn33-pose-samples.json').read_text());z=np.load(p/'formula-ax26-segmented-control-open.npz');geo=z['hard'];_,actual=load_export(p/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin');sh=source_shapes();
 # Exact source open inner wall of pod. No caps are authored.
 a=np.arange(36)*2*np.pi/36;rd=lambda q:np.sign(q)*abs(q)**.61;U=np.linspace(0,1,6)[:,None];V=rd(np.sin(a))[None,:];co=rd(np.cos(a))[None,:];intake=[]
 for s in (-1,1):
  yy=s*(44.5-U)+(25.4-2*U)*co;xx=37+U*(20+3*V);zz=42.3+1.1*U+V*(9.3-1.6*U)+.95*np.sin(np.pi*U);pp=np.stack([xx,yy,zz],axis=-1)
  for i in range(5):
   for j in range(36):k=(j+1)%36;intake.extend([(pp[i,j],pp[i,k],pp[i+1,j]),(pp[i+1,j],pp[i,k],pp[i+1,k])])
 sh['intake']=np.array(intake);srcgeo=np.concatenate([sh[k] for k in ('rail','upperpod','lowerpod','nose','intake')]);sg=TriangleHash(srcgeo);outer=TriangleHash(np.concatenate([sh[k] for k in ('rail','upperpod','lowerpod','nose','intake')])[:,:,[0,2,1]],3)
 src=inspect.getsource(pose).replace('def pose(','def altpose(').replace('wheel_z=56.8):','wheel_z=56.8,pros=None):').replace('for pole in poles:','for pole in poles[side]:').replace('for pro in (0,5):','for pro in pros[side]:');scope=dict(globals());exec(src,scope);altpose=scope['altpose'];W=np.array([44,0,56.8]);Q=rot_y(-9);wheel=(z['wheel']-W)@Q
 dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ns=dom[m.triangles];moving=np.any(np.array([[('arm' in b or 'hand' in b or 'finger_' in b or 'thumb_' in b or 'clavicle' in b) for b in row] for row in ns]),axis=1)
 x=np.arange(-30.,57.01,1.);zz=np.arange(15.,72.01,1.);raw=np.zeros((len(x),len(zz)));poses={};base=TriangleHash(geo);hits=set()
 for st in (0,15,-15,33,-33):
  if st==0:H,ps,_=pose(m,profiles['0'],head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,))
  else:
   u=samples[str(abs(st))];side='R' if st>0 else 'L';other='L' if side=='R' else 'R';pr=copy.deepcopy(profiles['0']);pr[side]=profiles[str(u['profile'])][side];H,ps,_=altpose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles={side:(u['pole'],),other:(u['other_pole'],)},steer=st,pros={side:(u['pro'],),other:(0,)})
  t=deform_skin(m,ps)[m.triangles];w=wheel@(Q@axis_rot([1,0,0],st)).T+W;poses[st]=(t,w);pp=base.intersection_pairs(t);hits.update(pp[:,1].tolist());print('base',st,len(pp),flush=True)
  bg=TriangleHash(np.concatenate([t,w])[:,:,[0,2,1]],3)
  for i,X in enumerate(x):
   for j,Z in enumerate(zz):
    h=bg.vertical_hits(X,Z)
    if len(h):raw[i,j]=max(raw[i,j],max(abs(h)))
 # 1cm fine measured field; 2cm guard protects coarse-liner interpolation.
 need=maximum_filter(raw,size=5);need=np.where(need>0,need+.65,0.);cache={}
 def demand(X,Z):
  i,j=X-x[0],Z-zz[0]
  if i<0 or j<0 or i>=len(x)-1 or j>=len(zz)-1:return 0.
  a,b=int(i),int(j);u,v=i-a,j-b;return (1-u)*(1-v)*need[a,b]+u*(1-v)*need[a+1,b]+(1-u)*v*need[a,b+1]+u*v*need[a+1,b+1]
 def cap(X,Z):
  key=round(float(X),6),round(float(Z),6)
  if key not in cache:
   q=outer.vertical_hits(*key);cache[key]=max(abs(q)) if len(q) else 0.
  return cache[key]
 # Record active delta only where the measured moving body actually touched
 # the prior hard volume; nearby faces define a continuous local aperture.
 ids=set(hits)
 for i in hits:q=geo[i];ids.update(base.query(q.min(0)-1.5,q.max(0)+1.5))
 origkeys={tuple(sorted(tuple(r) for r in np.rint(t*1000).astype(int))) for t in actual[1]};active=np.zeros_like(raw,dtype=bool);out=[];removed=0;unowned=[];outer_req=[]
 owners=[]
 for i,t in enumerate(geo):
  if i not in ids:out.append(t);continue
  key=tuple(sorted(tuple(r) for r in np.rint(t*1000).astype(int)));is_orig=key in origkeys
  if is_orig:
   near=sg.query(t.min(0)-.003,t.max(0)+.003)
   if not len(near) or max(point_surface_dist(t,srcgeo[near]))>.003:
    if i in hits:unowned.append(i)
    out.append(t);continue
  if t[:,0].min()<-35 or t[:,0].max()>57 or t[:,2].min()<15 or np.min(abs(t[:,1]))<.5:out.append(t);continue
  owners.append((i,int(i in hits)))
  # Only actual long colliding source faces get adaptive local subdivisions.
  subs=split(t,2.) if i in hits and max(np.linalg.norm(t[0]-t[1]),np.linalg.norm(t[1]-t[2]),np.linalg.norm(t[2]-t[0]))>4. else [t]
  for t in subs:
   # Signed distance to a continuous lateral void. Clip inner faces, rather
   # than displace all their vertices and compound a highly subdivided mesh.
   d=np.array([abs(v[1])-demand(v[0],v[2]) for v in t]);
   if np.all(d>=0):out.append(t);continue
   # Protect actual outer skin. Only the measured exposed rail-lip zone is
   # permitted to grow, separately returned as a controlled local envelope.
   isouter=np.array([abs(v[1])>=cap(v[0],v[2])-.08 for v in t]);
   if np.any(isouter & (d<0)):
    q=t.copy();good=True
    for j in range(3):
     if isouter[j] and d[j]<0:
      X,Z=t[j,0],t[j,2];o=cap(X,Z);r=demand(X,Z)+1.2
      if not (15<=X<=52 and 49<=Z<=58 and r-o<=3.8):good=False;break
      q[j,1]=np.sign(t[j,1])*max(abs(t[j,1]),r);outer_req.append([X,Z,r-o])
    if good:t=q;d=np.array([abs(v[1])-demand(v[0],v[2]) for v in t])
    else:out.append(t);continue
   # clip triangle to signed outside; new boundary follows measured cavity.
   poly=[]
   for j,v in enumerate(t):
    k=(j+1)%3;w=t[k];a,b=d[j],d[k]
    if a>=0:poly.append(v)
    if (a<0 and b>0) or (a>0 and b<0):poly.append(v+(w-v)*(a/(a-b)))
   if len(poly)>=3:out.extend([np.array([poly[0],poly[j],poly[j+1]]) for j in range(1,len(poly)-1)])
   removed+=1
   lo=t.min(0);hi=t.max(0);i0=max(0,int(np.floor(lo[0]-x[0])));i1=min(len(x),int(np.ceil(hi[0]-x[0]))+1);j0=max(0,int(np.floor(lo[2]-zz[0])));j1=min(len(zz),int(np.ceil(hi[2]-zz[0]))+1);active[i0:i1,j0:j1]=True
 # One parametric surface per side, 2cm cells only in actual cut region.
 # Top/no outer: leave open. The local lip is the only allowed outer addition.
 active=maximum_filter(active,size=3);liner=[]
 for i in range(0,len(x)-2,2):
  for j in range(0,len(zz)-2,2):
   if not active[i:i+3,j:j+3].any():continue
   corners=[(x[i],zz[j]),(x[i+2],zz[j]),(x[i],zz[j+2]),(x[i+2],zz[j+2])];r=[demand(X,Z) for X,Z in corners];o=[cap(X,Z) for X,Z in corners]
   if min(r)<=0 or min(o)<=0:continue
   if any(a+1.2>b and not(15<=X<=52 and 49<=Z<=58 and a+1.2-b<=3.8) for (X,Z),a,b in zip(corners,r,o)):continue
   for s in (-1,1):
    P=np.array([[X,s*a,Z]for (X,Z),a in zip(corners,r)]);liner.extend([(P[0],P[1],P[2]),(P[2],P[1],P[3])])
 result=np.concatenate([np.array(out),np.array(liner)]) if liner else np.array(out)
 # Save actual source IDs and scalar grid, not a replacement exterior.
 np.savez(p/'formula-ax26-native-clip-parameters.npz',need=need,active=active,owners=np.asarray(owners),hits=np.asarray(sorted(hits)),liner=np.asarray(liner))
 g=TriangleHash(result);print('source faces',len(geo),'clipped',removed,'liner faces',len(liner),'final faces',len(result),'outer max',max([r[2]for r in outer_req],default=0.),'unowned',len(unowned),flush=True);checks={}
 for st,(t,w) in poses.items():
  pa=g.intersection_pairs(t);wp=g.intersection_pairs(w);checks[st]=dict(body=len(pa),wheel=len(wp),groups=dict(collections.Counter(ns[pa[:,0],0])));print(st,checks[st],flush=True)
 np.savez(p/'formula-ax26-parametric-liner-refined-candidate.npz',hard=result);(p/'formula-ax26-parametric-liner-refined-proof.json').write_text(json.dumps(dict(checks=checks,original_faces=len(geo),clipped_faces=removed,liner_faces=len(liner),result_faces=len(result),outer_req=outer_req,unowned=unowned,limits='offline candidate; edge/physical thickness, belts and all other angles remain unverified'),indent=2))
if __name__=='__main__':main()
