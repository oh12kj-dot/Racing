"""One bounded offline AX26 ±33 degree visual opening feasibility attempt.
No runtime/physics changes; backed by actual RFIT, exact glove profiles and
V17 body samples. Larger angles, transitions and full restraint still unverified.
"""
from formula_ax26_wheel44_corridor import aperture_new,split
from formula_ax26_adult_candidate import *
from formula_ax26_seat_support import patch_grid
from formula_ax26_wheel44_harness import strip
from scipy.ndimage import maximum_filter
from scipy.spatial import cKDTree
import inspect,copy,collections

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);profiles=json.loads((p/'formula-v17-grip-profiles-0-5-10-15.json').read_text());samples=json.loads((p/'formula-ax26-turn33-pose-samples.json').read_text());_,parts=load_export(p/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin');geo=parts[1];sh=source_shapes();sh['uppertrim']=loft([(48,21,48,54,0),(57,20,51,56,0),(78,16,54,56.7,0),(122,7,50,51.9,0),(135,3,49,50.8,0)],.63)
 # Same fixed-length body solver, with measured side-specific pole/protraction.
 src=inspect.getsource(pose).replace('def pose(','def altpose(').replace('wheel_z=56.8):','wheel_z=56.8,pros=None):').replace('for pole in poles:','for pole in poles[side]:').replace('for pro in (0,5):','for pro in pros[side]:');scope=dict(globals());exec(src,scope);altpose=scope['altpose']
 W=np.array([44.,0,56.8]);Q0=rot_y(-9.);wheel=(parts[7]-[34,0,56.8])@Q0;dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ns=dom[m.triangles];isgroup=lambda x:np.all(np.isin(ns,x),axis=1);torso=isgroup(['pelvis','spine_lower','spine_upper','chest']);arms=[isgroup(['upperarm_'+s,'forearm_'+s]) for s in ('R','L')];poses={};checks={};x=np.arange(-28.,76.,.5);z=np.arange(15.,71.,.5);env0=np.zeros((len(x),len(z)))
 for st in (0,5,10,15,20,25,30,33,-5,-10,-15,-20,-25,-30,-33):
  if st==0:H,ps,met=pose(m,profiles['0'],head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,))
  else:
   q=samples[str(abs(st))];side='R' if st>0 else 'L';other='L' if side=='R' else 'R';pr=copy.deepcopy(profiles['0']);pr[side]=profiles[str(q['profile'])][side];H,ps,met=altpose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles={side:(q['pole'],),other:(q['other_pole'],)},steer=st,pros={side:(q['pro'],),other:(0,)})
  t=deform_skin(m,ps)[m.triangles];w=wheel@(Q0@axis_rot([1,0,0],st)).T+W;ss=[len(TriangleHash(t[torso]).intersection_pairs(t[q])) for q in arms];ab=len(TriangleHash(t[arms[0]]).intersection_pairs(t[arms[1]]));skinw=len(TriangleHash(w).intersection_pairs(t));checks[st]=dict(self_arm_torso=ss,arm_arm=ab,wheel_skin=skinw,wrist=[q['wrist'] for q in met]);poses[st]=(H,ps,t,w);print('pose',st,checks[st],flush=True)
  g=TriangleHash(np.concatenate([t,w])[:,:,[0,2,1]],3)
  for i,X in enumerate(x):
   for j,Z in enumerate(z):
    h=g.vertical_hits(X,Z)
    if len(h):env0[i,j]=max(env0[i,j],max(abs(h)))
 env=maximum_filter(env0,size=3);env=np.where(env>0,env+.5,0.);outer=TriangleHash(np.concatenate([sh[k] for k in ('rail','upperpod','lowerpod','nose')])[:,:,[0,2,1]],3);cache={}
 def oldouter(X,Z):
  key=(round(float(X),6),round(float(Z),6))
  if key not in cache:
   r=outer.vertical_hits(*key);cache[key]=max(abs(r)) if len(r) else None
  return cache[key]
 def needed(v):
  X,Z=v[0],v[2];ii=(X-x[0])/.5;jj=(Z-z[0])/.5
  if ii<0 or jj<0 or ii>=len(x)-1 or jj>=len(z)-1:return 0.
  i,j=int(ii),int(jj);u,vv=ii-i,jj-j
  return (1-u)*(1-vv)*env[i,j]+u*(1-vv)*env[i+1,j]+(1-u)*vv*env[i,j+1]+u*vv*env[i+1,j+1]
 # Mark exterior only against the full authored outer source. Preserve
 # existing outer surface everywhere except the minimum measured opening.
 # Thin visual shell wall parameter is 1.5 cm, not an FIA safety thickness.
 def move(base,label):
  out=[];exterior=[]
  for tri in base:
   lo,hi=tri.min(0),tri.max(0);i0=max(0,int(np.floor((lo[0]-x[0])/.5)));i1=min(len(x),int(np.ceil((hi[0]-x[0])/.5))+1);j0=max(0,int(np.floor((lo[2]-z[0])/.5)));j1=min(len(z),int(np.ceil((hi[2]-z[0])/.5))+1)
   if i0>=i1 or j0>=j1 or np.min(abs(tri[:,1]))>=env[i0:i1,j0:j1].max()+1.5 or (label=='nose' and lo[0]>=70):out.append(tri);continue
   for q in split(tri,1.5):
    b=q.copy()
    for k,a in enumerate(q):
     if label=='nose' and (a[0]>=70 or abs(a[1])<=1):continue
     need=needed(a);orig=oldouter(a[0],a[2]);ay=abs(a[1]);isouter=orig is not None and ay>=orig-.08
     if need<=0:continue
     # Cap visible outer changes to a local near-rim region; all distant
     # bodywork remains unchanged and any unresolved intersection fails.
     if isouter:
      req=need+1.5
      if req>ay and 15<=a[0]<=52 and 49<=a[2]<=58:
       b[k,1]=np.sign(a[1])*req;exterior.append([a[0],a[2],req-ay])
     elif need>ay:
      # Interior overlapping components can move within the original/new shell.
      cap=(max(orig,need+1.5)-1.5) if orig is not None and 15<=a[0]<=52 and 49<=a[2]<=58 else (max(0,orig-1.5) if orig is not None else need)
      b[k,1]=np.sign(a[1])*max(ay,min(need,cap))
    out.append(b)
  e=np.array(exterior);print(label,'outer vertices moved',len(e),'max',float(e[:,2].max()) if len(e) else 0.,'bounds',e.min(0).tolist() if len(e) else [],e.max(0).tolist() if len(e) else [],flush=True);return np.array(out),e.tolist()
 tree=cKDTree(geo.mean(1));excluded=set();corrected=[];original=[];ext={}
 for name in ('rail','upperpod','lowerpod','nose','uppertrim','belt','column'):
  source=sh[name];dist,near=tree.query(source.mean(1),k=4);ids=[]
  for tr,ds,row in zip(source,dist,near):
   for d,i in zip(ds,row):
    if d>.003:break
    if np.linalg.norm(tr[:,None,:]-geo[i][None,:,:],axis=2).min(1).max()<.003:ids.append(int(i));break
  h=TriangleHash(source,5);lo=source.min((0,1))-.003;hi=source.max((0,1))+.003;known=set(ids)
  for i in np.flatnonzero(np.all(geo.min(1)>=lo,1)&np.all(geo.max(1)<=hi,1)):
   if i in known or i in excluded:continue
   tr=geo[i];idx=h.query(tr.min(0)-.003,tr.max(0)+.003)
   if len(idx) and np.max(point_surface_dist(tr,source[idx]))<.003:ids.append(int(i))
  excluded.update(ids);base=geo[np.array(sorted(set(ids)),int)];print('matched',name,len(base),flush=True)
  if name in ('belt','column'):continue
  if name=='uppertrim':
   # Shorten only the visual trim rear beginning; identical forward profiles.
   X=53.3;f=(X-48)/9;corrected.append(loft([(X,21-f,48+3*f,54+2*f,0),(57,20,51,56,0),(78,16,54,56.7,0),(122,7,50,51.9,0),(135,3,49,50.8,0)],.63));continue
  original.append(base)
  if name=='nose':base=base[~np.all(abs(base[:,:,0]-47)<.002,axis=1)];corrected.append(aperture_new())
  changed,e=move(base,name);corrected.append(changed);ext[name]=e
 remain=geo[np.array(sorted(set(range(len(geo)))-excluded),int)];column=rod([48,0,57],[59,0,49],2.5,16,1.);result=np.concatenate([remain,*corrected,column]);g=TriangleHash(result);col=TriangleHash(column);seat=json.loads((p/'formula-ax26-wheel44-seat.json').read_text());harness=json.loads((p/'formula-ax26-wheel44-harness-final-static.json').read_text());fixed=np.concatenate([np.array(seat[k]['triangles']) for k in ('cushion','back')]+[np.array(harness[s]['lap_triangles']) for s in ('-1','1')]+[np.array(json.loads((p/'formula-ax26-wheel44-foot-support.json').read_text())['triangles'])]);fg=TriangleHash(fixed)
 for st,(H,ps,t,w) in poses.items():
  b=len(g.intersection_pairs(t));ww=len(g.intersection_pairs(w));cc=len(col.intersection_pairs(w));fixedskin=len(fg.intersection_pairs(t));checks[st].update(hard_skin=b,wheel_hard=ww,wheel_column=cc,fixed_support_skin=fixedskin);print('hard',st,checks[st],flush=True)
 # Persist actual mesh for a bounded follow-up strap comparison, not runtime.
 np.savez(p/'formula-ax26-turn33-candidate.npz',hard=result,fixed=fixed,outer_original=np.concatenate(original),outer_candidate=np.concatenate(corrected[:-1]) if False else np.concatenate(corrected));(p/'formula-ax26-turn33-candidate.json').write_text(json.dumps(dict(checks=checks,outer_vertex_changes=ext,limits='offline sample only, no interpolation or exact FIA model'),indent=2),encoding='utf8')
if __name__=='__main__':main()
