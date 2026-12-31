"""Exact changed V18 palette proof against previous Road skin captures."""
from gt3_style1_4_grounded_package import *
from road_knee_clearance import parse_pose
from road_gr86_lower_package_root import read_actual
from road_v2_geometry import SkinModel
from scipy.spatial import cKDTree
import re
w=np.load(p/'gt3-v18-local-palette-weights.npz');md=SkinModel(m.vertices,m.triangles,w['joints'],w['weights'],m.names,m.rest_positions,m.parent_names,m.materials);changed=np.any(np.isin(m.triangles,w['changed_ids']),axis=1)
def pose(log):
 Q,P,err=parse_pose(log,r);pro=list(map(float,re.search(r'selected_pro=([-0-9.]+),([-0-9.]+)',log).groups()));s='R'if pro[0]<=pro[1]else'L';sg=-1. if s=='R'else 1.;B=P['clavicle_'+s][0]@axis_rot([0,0,1],sg*min(pro));root=P['clavicle_'+s][1];base=r['clavicle_'+s];H=(P['thigh_R'][1]+P['thigh_L'][1])/2.
 P['pelvis']=(np.eye(3),H+r['pelvis'])
 for n in ('spine_lower','spine_upper','chest'):P[n]=(B,root+B@(r[n]-base))
 return Q,P,err
def match_actual(act,old,new,idx):
 tree=cKDTree(act.mean(1));near=tree.query(old.mean(1),k=min(8,len(act)))[1];out=act.copy();mapped=[];errs=[];fail=[]
 for a,(tt,nn,js)in enumerate(zip(old,new,near)):
  best=None
  for j in np.atleast_1d(js):
   D=np.linalg.norm(tt[:,None]-act[j][None],axis=2);perm=np.argmin(D,axis=1)
   if len(set(perm))!=3:continue
   e=float(D[np.arange(3),perm].max())
   if best is None or e<best[0]:best=(e,int(j),perm)
  if best is None or best[0]>.12:fail.append(int(idx[a]));continue
  e,j,perm=best
  if j in mapped:fail.append(int(idx[a]));continue
  # Apply only palette displacement to actual UE skin vertices; exact
  # unchanged actual positions and triangle correspondence preserved.
  out[j,perm]+=nn-tt;mapped.append(j);errs.append(e)
 return out,np.array(mapped,int),errs,fail
base=p/'runtime-road-approx-seven-focused-physical';rows=[]
for frame in (1264,1266,805,806):
 f=base/(f'cockpit.txt.car-23-{frame}' if frame==1264 else f'cockpit.txt.skin-export-car-23-{frame}');log=f.read_text();Q,P,err=pose(log);nam=np.array(m.names);known0=np.sum(np.isin(nam[m.joints],list(P))*m.weights,axis=1)>.999999;known1=np.sum(np.isin(nam[md.joints],list(P))*md.weights,axis=1)>.999999;known=np.all((known0&known1)[m.triangles],axis=1);ii=np.flatnonzero(known);sel=np.flatnonzero(changed&known);a=deform_skin(m,P)[m.triangles];b=deform_skin(md,P)[m.triangles];rest=m.vertices[m.triangles]
 e=lambda z:np.linalg.norm(z-np.roll(z,1,axis=1),axis=2);e0=e(rest[ii]);a0=e(a[ii]);a1=e(b[ii]);ratio0=np.divide(a0,e0,out=np.zeros_like(a0),where=e0>.3);ratio1=np.divide(a1,e0,out=np.zeros_like(a1),where=e0>.3);rr=dict(frame=frame,known_faces=len(ii),affected_faces=len(sel),unknown_affected=int(np.sum(changed&~known)),max_ratio_before=float(ratio0.max()),max_ratio_after=float(ratio1.max()),edges_over4_before=int(np.sum(ratio0>4)),edges_over4_after=int(np.sum(ratio1>4)),specific_faces={str(i):{'before':e(a[i:i+1])[0].tolist(),'after':e(b[i:i+1])[0].tolist()}for i in (15715,3399,17501,6585)})
 if frame!=1264:
  act=read_actual(Path(str(f)+'.bin'))[20].astype(float);new,mi,errs,fail=match_actual(act,a[sel],b[sel],sel);rr.update(actual_mapped=len(mi),actual_unmapped=len(fail),mapping_error=max(errs,default=999.),unmapped_ids=fail)
  mask=np.ones(len(act),bool);mask[mi]=False;ah=TriangleHash(act[mask],3.)
  oldpairs=ah.intersection_pairs(act[mi]);newpairs=ah.intersection_pairs(new[mi])
  oldset={tuple(x)for x in oldpairs};newset={tuple(x)for x in newpairs};rr['changed_vs_unchanged_self']=dict(before=len(oldpairs),after=len(newpairs),new_pairs=len(newset-oldset),resolved=len(oldset-newset))
  # Exact current package source hard: source 15 shell/glass and modified
  # carpet/steering column trim map, original source matched prior screen.
  _,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.15.bin');parts[2]=parts[2].copy();parts[2][21317:21317+160]=np.load(p/'midengined-carpet-recessed-terminal-candidates.npz')['15']
  col=np.load(p/'midengined-15-actual-lean-column.npy');parts[2][32053:32053+72]=col
  wl=(parts[7]-np.array([22.,-37.,72.]))@rot_y(14.);wheel=wl@Q.T+np.array([18.,-37.,75.]);h={k:TriangleHash(t,5.)for k,t in [('shell',parts[1]),('trim',parts[2]),('glass',parts[3]),('wheel',wheel)]};seat=np.load(p/'midengined-15-final-seat-diagnostic.npz');h.update({z:TriangleHash(seat[z],3.)for z in ('Cmesh','Bmesh','Hmesh','mounts')});rr['hard_changed']={k:[len(ch.intersection_pairs(act[mi])),len(ch.intersection_pairs(new[mi]))]for k,ch in h.items()}
  np.savez_compressed(p/f'revuelto-v18-local-palette-{frame}-actual-candidate.npz',old=act,new=new,matched_ids=mi)
 rows.append(rr);print({k:v for k,v in rr.items()if k not in ('specific_faces','unmapped_ids')},flush=True)
(p/'revuelto-v18-local-palette-actual-proof.json').write_text(json.dumps(rows,indent=2))
