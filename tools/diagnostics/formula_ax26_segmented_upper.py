"""Segmented AX26 upper-only delta on previously accepted fixed lower cabin.
Control aperture prepared separately, no blanket thickness clamp/regression.
This is an offline feasibility check at five exact representative poses.
"""
from formula_ax26_cabin_envelope import split
from formula_ax26_adult_candidate import *
from scipy.ndimage import maximum_filter
import inspect,copy,collections

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);profiles=json.loads((p/'formula-v17-grip-profiles-0-5-10-15.json').read_text());samples=json.loads((p/'formula-ax26-turn33-pose-samples.json').read_text());z=np.load(p/'formula-ax26-segmented-control-open.npz');geo=z['hard'];_,original=load_export(p/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin');sh=source_shapes();outer=TriangleHash(np.concatenate([sh[k] for k in ('rail','upperpod','lowerpod','nose')])[:,:,[0,2,1]],3)
 src=inspect.getsource(pose).replace('def pose(','def altpose(').replace('wheel_z=56.8):','wheel_z=56.8,pros=None):').replace('for pole in poles:','for pole in poles[side]:').replace('for pro in (0,5):','for pro in pros[side]:');scope=dict(globals());exec(src,scope);altpose=scope['altpose'];W=np.array([44,0,56.8]);Q=rot_y(-9);wheel=(z['wheel']-W)@Q;dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ns=dom[m.triangles];moving=np.any(np.array([[('arm' in b or 'hand' in b or 'finger_' in b or 'thumb_' in b or 'clavicle' in b) for b in row] for row in ns]),axis=1)
 x=np.arange(-30.,54.01,.5);zz=np.arange(15.,71.01,.5);env0=np.zeros((len(x),len(zz)));poses={};old=TriangleHash(geo);hits=set()
 for st in (0,15,-15,33,-33):
  if st==0:H,ps,_=pose(m,profiles['0'],head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,))
  else:
   u=samples[str(abs(st))];side='R' if st>0 else 'L';other='L' if side=='R' else 'R';pr=copy.deepcopy(profiles['0']);pr[side]=profiles[str(u['profile'])][side];H,ps,_=altpose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles={side:(u['pole'],),other:(u['other_pole'],)},steer=st,pros={side:(u['pro'],),other:(0,)})
  t=deform_skin(m,ps)[m.triangles];w=wheel@(Q@axis_rot([1,0,0],st)).T+W;poses[st]=(t,w);p0=old.intersection_pairs(t);hits.update(p0[:,1].tolist());hits.update(old.intersection_pairs(w)[:,1].tolist());print('base',st,len(p0),flush=True)
  bg=TriangleHash(np.concatenate([t[moving],w])[:,:,[0,2,1]],3)
  for i,X in enumerate(x):
   for j,Z in enumerate(zz):
    h=bg.vertical_hits(X,Z)
    if len(h):env0[i,j]=max(env0[i,j],max(abs(h)))
 env=maximum_filter(env0,size=5);env=np.where(env>0,env+.65,0.);cache={}
 def outer_at(X,Z):
  key=(round(float(X),6),round(float(Z),6))
  if key not in cache:
   r=outer.vertical_hits(*key);cache[key]=max(abs(r)) if len(r) else None
  return cache[key]
 def need(a):
  X,Z=a[0],a[2];ii=(X-x[0])/.5;jj=(Z-zz[0])/.5
  if ii<0 or jj<0 or ii>=len(x)-1 or jj>=len(zz)-1:return 0.
  i,j=int(ii),int(jj);u,v=ii-i,jj-j;return (1-u)*(1-v)*env[i,j]+u*(1-v)*env[i+1,j]+(1-u)*v*env[i,j+1]+u*v*env[i+1,j+1]
 # Only source-supported rail/pod/nose surfaces may be modified. Already
 # retessellated inner surfaces from the static exact mesh are identified by
 # their absence from unchanged original RFIT vertices, not arbitrary extents.
 origkeys={tuple(sorted(tuple(row) for row in np.rint(t*1000).astype(int))) for t in original[1]};srcgeo=np.concatenate([sh[k] for k in ('rail','upperpod','lowerpod','nose')]);sg=TriangleHash(srcgeo);candidate_ids=set(hits)
 # Add one-cell neighboring triangles in the actual collision footprint.
 for idx in hits:
  t=geo[idx];candidate_ids.update(old.query(t.min(0)-1.,t.max(0)+1.))
 out=[];modified=0;outermoves=[];unowned=[]
 for idx,tri in enumerate(geo):
  if idx not in candidate_ids or tri[:,0].min()>=53.3:out.append(tri);continue
  key=tuple(sorted(tuple(row) for row in np.rint(tri*1000).astype(int)));orig=key in origkeys
  if orig:
   nn=sg.query(tri.min(0)-.003,tri.max(0)+.003)
   if not len(nn) or max(point_surface_dist(tri,srcgeo[nn]))>.003:
    if idx in hits:unowned.append(idx)
    out.append(tri);continue
  # The remaining synthetic source candidate is still restricted to the
  # measured original local rail/pod wall, not the front liner or elsewhere.
  if tri[:,0].max()>53.3 or tri[:,0].min()<-35 or tri[:,2].min()<15 or np.min(abs(tri[:,1]))<.5:out.append(tri);continue
  for q in split(tri,1.5):
   b=q.copy()
   for j,a in enumerate(q):
    r=need(a);ay=abs(a[1]);o=outer_at(a[0],a[2]);lip=15<=a[0]<=52 and 49<=a[2]<=58
    if r<=0:continue
    if o is not None and ay>=o-.08:
     # Outer skin can only grow in the measured local aperture. Never shrink.
     if lip and r+1.2>ay and r+1.2-o<=3.8:b[j,1]=np.sign(a[1])*(r+1.2);outermoves.append([a[0],a[2],r+1.2-ay])
    elif r>ay:
     cap=(max(o,r+1.2)-1.2 if lip and r+1.2-o<=3.8 else max(o-1.2,ay)) if o is not None else ay
     b[j,1]=np.sign(a[1])*max(ay,min(r,cap))
   if not np.array_equal(b,q):modified+=1
   out.append(b)
 result=np.asarray(out);g=TriangleHash(result);print('modified',modified,'unowned collision tris',len(unowned),'outer max',max((r[2]for r in outermoves),default=0.),flush=True);checks={}
 for st,(t,w) in poses.items():
  pa=g.intersection_pairs(t);wp=g.intersection_pairs(w);checks[st]=dict(body_pairs=len(pa),wheel_noncolumn=len(wp),body_groups=dict(collections.Counter(ns[pa[:,0],0])),bounds=[result[pa[:,1]].min((0,1)).tolist(),result[pa[:,1]].max((0,1)).tolist()] if len(pa) else []);print(st,checks[st],flush=True)
 np.savez(p/'formula-ax26-segmented-upper-candidate.npz',hard=result,column=z['column'],wheel=z['wheel']);(p/'formula-ax26-segmented-upper-proof.json').write_text(json.dumps(dict(checks=checks,modified=modified,unowned=unowned,outer_moves=outermoves,limits='offline only, exact five sampled poses; normal activation forbidden'),indent=2),encoding='utf8')
if __name__=='__main__':main()
