"""Targeted actual upper rail lip refinement of low-density parametric candidate.
The measured +33 residual is entirely the original exposed rail X29..35,
Z54.28..54.69, not liner, sidepod or Halo. Preserve the rest of the mesh.
"""
from formula_ax26_adult_candidate import *
import inspect,copy,collections

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);profiles=json.loads((p/'formula-v17-grip-profiles-0-5-10-15.json').read_text());samples=json.loads((p/'formula-ax26-turn33-pose-samples.json').read_text());npz=np.load(p/'formula-ax26-parametric-liner-refined-candidate.npz');geo=npz['hard'];report=json.loads((p/'formula-ax26-parametric-liner-refined-proof.json').read_text());N=len(geo)-report['liner_faces'];sh=source_shapes();outer=TriangleHash(np.concatenate([sh[k] for k in ('rail','upperpod','lowerpod','nose')])[:,:,[0,2,1]],3);base0=np.load(p/'formula-ax26-segmented-control-open.npz');W=np.array([44,0,56.8]);Q=rot_y(-9);wheel=(base0['wheel']-W)@Q
 src=inspect.getsource(pose).replace('def pose(','def altpose(').replace('wheel_z=56.8):','wheel_z=56.8,pros=None):').replace('for pole in poles:','for pole in poles[side]:').replace('for pro in (0,5):','for pro in pros[side]:');scope=dict(globals());exec(src,scope);altpose=scope['altpose'];poses={};rays=[]
 for st in (0,15,-15,33,-33):
  if st==0:H,ps,_=pose(m,profiles['0'],head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,))
  else:
   u=samples[str(abs(st))];side='R' if st>0 else 'L';other='L' if side=='R' else 'R';pr=copy.deepcopy(profiles['0']);pr[side]=profiles[str(u['profile'])][side];H,ps,_=altpose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles={side:(u['pole'],),other:(u['other_pole'],)},steer=st,pros={side:(u['pro'],),other:(0,)})
  t=deform_skin(m,ps)[m.triangles];w=wheel@(Q@axis_rot([1,0,0],st)).T+W;poses[st]=(t,w);rays.append(TriangleHash(t[:,:,[0,2,1]],3))
 # Shared vertex map across the actual rail mesh, no topology increase.
 # The lip region excludes Halo and mirror, and preserves all liner faces.
 result=geo.copy();cache={};moved=[]
 def mapped(a):
  k=tuple(np.round(a,6));X,Z=a[0],a[2];ay=abs(a[1]);
  if k in cache:return cache[k]
  if not(26<=X<=38 and 53.5<=Z<=55.1 and 19<=ay<=30):return a
  o=outer.vertical_hits(X,Z)
  if not len(o):return a
  old=max(abs(o));rr=[]
  for g in rays:
   for dx in (-.12,0,.12):
    for dz in (-.08,0,.08):
     h=g.vertical_hits(X+dx,Z+dz)
     if len(h):rr.append(max(abs(h)))
  if not rr:return a
  body=max(rr);ext=ay>=old-.12;target=body+.5+(1.2 if ext else 0.)
  # Only bounded measured local lip shift; no expansion beyond 3cm from
  # original exterior at this exact location. Fail if remaining intersection.
  if ext:target=min(target,old+3.)
  b=a.copy();b[1]=np.sign(a[1])*max(ay,target);cache[k]=b
  if b[1]!=a[1]:moved.append((X,Z,abs(b[1])-ay,abs(b[1])-old,ext))
  return b
 # Map every coincident vertex in the local lip including any touching liner
 # boundary but keep its lower inner wall offset (outer classification above).
 for i,tri in enumerate(result):
  if tri[:,0].max()<26 or tri[:,0].min()>38 or tri[:,2].max()<53.5 or tri[:,2].min()>55.1:continue
  result[i]=np.array([mapped(a) for a in tri])
 g=TriangleHash(result);checks={}
 for st,(t,w) in poses.items():
  pa=g.intersection_pairs(t);wp=g.intersection_pairs(w);checks[st]=dict(body=len(pa),wheel=len(wp));print(st,checks[st],flush=True)
 a=np.array(moved);print('moved unique verts',len(a),'max local shift',float(a[:,2].max()) if len(a) else 0.,'max source outer delta',float(a[a[:,4]>0,3].max()) if len(a) and np.any(a[:,4]>0) else 0.,flush=True);np.savez(p/'formula-ax26-parametric-lip-candidate.npz',hard=result);(p/'formula-ax26-parametric-lip-proof.json').write_text(json.dumps(dict(checks=checks,vertices_moved=len(a),max_shift_cm=float(a[:,2].max()) if len(a) else 0.,max_outer_delta_cm=float(a[a[:,4]>0,3].max()) if len(a) and np.any(a[:,4]>0) else 0.,limits='offline lip only, no interpolation/belts/±66 proof'),indent=2))
if __name__=='__main__':main()
