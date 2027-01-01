"""Continuous connected axillary junction corrective shape, single diagnostic.
One canonical A mesh; actual fixed Crest/AX26 neutral skeletons. Rebuild
the whole sewn shoulder region with the same local vertex correspondence
and exact fixed torso+distal ring boundary, not moving separate cylinders.
Cubic Hermite material paths use measured seam tangents. Local capped
volume matches the canonical body patch via one scalar radial correction.
No GLB/import, no runtime dynamic remesh, no GH/body/hand/seat changes.
"""
from road_v22_cayman_true_neutral import *
from collections import defaultdict,Counter
from scipy.optimize import brentq
ref=V.copy();tri=G;tags=tag22
def side_info(s):
 b0=864 if s=='R'else 1504;c0=0 if s=='R'else 24
 seq=[11*48+k%48 for k in range(c0-6,c0+7)]+[i*48+(c0+6)%48 for i in range(12,16)]+[15*48+k%48 for k in range(c0+5,c0-7,-1)]+[i*48+(c0-6)%48 for i in range(14,11,-1)]
 # Torso hole -> 2 bridge rows -> proximal sleeve0…4, at ~17cm
 # distal. Keep both boundary rings immutable.
 rings=np.array([seq]+[np.arange(b0+i*32,b0+(i+1)*32).tolist()for i in range(7)])
 extra=np.arange(b0+7*32,b0+8*32);ids=set(rings.ravel());faces=np.flatnonzero(np.all(np.isin(tri,tuple(ids)),axis=1)&np.isin(tags,[s,s+'J']))
 boundary=set(rings[0]);adj=defaultdict(set)
 for f in tri[tags=='T']:
  for a in f:
   if int(a) in boundary:adj[int(a)].update(int(i)for i in f if int(i) not in boundary)
 assert all(adj[int(a)] for a in rings[0])
 # Identify true directed cap boundaries from existing patch topology.
 cnt=Counter(tuple(sorted((int(a),int(b))))for f in tri[faces]for a,b in zip(f,np.roll(f,-1)))
 edges=[(int(b),int(a))for f in tri[faces]for a,b in zip(f,np.roll(f,-1))if cnt[tuple(sorted((int(a),int(b))))]==1]
 assert len(edges)==64
 caps=[]
 for rr in (rings[0],rings[-1]):
  rr=set(rr);ee=[(a,b)for a,b in edges if a in rr and b in rr];assert len(ee)==32;caps.append(ee)
 return rings,extra,faces,adj,caps
def volume_capped(q,faces,caps):
 t=q[tri[faces]];vol=np.einsum('ij,ij->i',t[:,0],np.cross(t[:,1],t[:,2])).sum()/6.
 for ed in caps:
  center=q[np.unique(ed)].mean(0);a=q[[i for i,j in ed]];b=q[[j for i,j in ed]];vol+=np.einsum('ij,ij->i',a,np.cross(b,np.repeat(center[None],len(a),axis=0))).sum()/6.
 return float(vol)
def circumference(q):return float(np.linalg.norm(q-np.roll(q,1,axis=0),axis=1).sum())
def sect_area(q,axis):
 u=unit(q[0]-q.mean(0));v=unit(np.cross(axis,u));u=unit(np.cross(v,axis));z=q@np.column_stack([u,v]);return abs(.5*float(np.dot(z[:,0],np.roll(z[:,1],-1))-np.dot(z[:,1],np.roll(z[:,0],-1))))
def morph_side(q,s):
 rings,extra,faces,adj,caps=side_info(s);N=len(rings)
 p=q[rings].copy();basis=ref[rings]
 # Cumulative canonical material length per curve gives stable indexing
 # across varying arm angles. Every section keeps its same 32 correspondence.
 lengths=np.linalg.norm(np.diff(basis,axis=0),axis=2);arc=np.vstack([np.zeros(32),np.cumsum(lengths,axis=0)]);t=arc/arc[-1]
 # Actual torso cross-boundary tangent estimated from the one-ring support
 # on immutable torso. Cancel the longitudinal boundary tangent component.
 start=p[0];end=p[-1];d0=np.empty_like(start);d1=np.empty_like(end)
 for k,a in enumerate(rings[0]):
  q0=start[k]-q[list(adj[int(a)])].mean(0)
  along=unit(start[(k+1)%32]-start[(k-1)%32])
  inward=q0-along*np.dot(q0,along)
  # Preserve actual outward continuation of torso surface through the seam.
  d0[k]=unit(inward)
  d1[k]=unit(q[extra[k]]-end[k])
 # Physically scaled endpoint derivatives: source material chord length,
 # limited by actual chord to keep endpoint tangents from generating loops.
 chord=np.linalg.norm(end-start,axis=1)
 tangent_length=np.minimum(arc[-1],1.5*chord)
 m0=d0*tangent_length[:,None];m1=d1*tangent_length[:,None]
 fresh=p.copy()
 for i in range(1,N-1):
  z=t[i][:,None];z2=z*z;z3=z2*z
  fresh[i]=(2*z3-3*z2+1)*start+(z3-2*z2+z)*m0+(-2*z3+3*z2)*end+(z3-z2)*m1
 # Correct entire patch local volume as one region. Use original reference
 # capped volume (not overlapping old pose). No torso boundary deformation.
 target=volume_capped(ref,faces,caps);old=volume_capped(q,faces,caps)
 weights=np.sin(np.pi*t.mean(1))**2;centers=fresh.mean(1)
 radial=fresh-centers[:,None,:]
 def body(k):
  out=q.copy()
  for i in range(1,N-1):out[rings[i]]=fresh[i]+k*weights[i]*radial[i]
  return out
 initial=volume_capped(body(0.),faces,caps)
 # A single monotonic root using bounded radial correction. If required
 # >20% of local cross-section, no legitimate source candidate. Do not
 # search additional shapes or relax volume/shape constraints.
 f=lambda k:volume_capped(body(k),faces,caps)-target
 root=None
 if f(-.2)*f(.2)<=0:root=brentq(f,-.2,.2,xtol=1.e-10)
 cand=body(root if root is not None else 0.)
 rec=[]
 for i in range(1,N-1):
  ids=rings[i];a=q[ids];b=cand[ids];axis=unit(p[min(i+1,N-1)].mean(0)-p[max(i-1,0)].mean(0))
  rec.append(dict(row=i,material_station=float(t[i].mean()),old_perimeter=circumference(a),canonical_perimeter=circumference(ref[ids]),new_perimeter=circumference(b),old_projected_area=sect_area(a,axis),new_projected_area=sect_area(b,axis),max_displacement_cm=float(np.linalg.norm(b-a,axis=1).max()),candidate_perimeter_ratio=circumference(b)/circumference(a),canonical_perimeter_ratio=circumference(b)/circumference(ref[ids])))
 return cand,dict(reference_capped_volume=target,old_posed_capped_volume=old,unadjusted_capped_volume=initial,corrected_capped_volume=volume_capped(cand,faces,caps),volume_delta_pct=100*(volume_capped(cand,faces,caps)-target)/target,radial_scale_root=root,max_patch_displacement_cm=float(np.linalg.norm((cand-q)[np.unique(rings)],axis=1).max()),rows=rec,unchanged_boundary=bool(np.array_equal(cand[rings[[0,-1]]],q[rings[[0,-1]]])),patch_face_count=len(faces),patch_vertex_count=len(np.unique(rings)))
def classify(q):
 t=q[G];vol=np.einsum('ij,ij->i',t[:,0],np.cross(t[:,1],t[:,2])).sum()/6.;sg=1. if vol>0 else -1.;pa=TriangleHash(t,4.).intersection_pairs(t);pairs=[(i,j)for i,j in pa if i<j and not np.intersect1d(G[i],G[j]).size];out={}
 for i,j in pairs:
  ca=tuple(sorted((str(tags[i]),str(tags[j]))));d1,a1=measure(t[i],t[j],sg);d2,a2=measure(t[j],t[i],sg);dd=max(d1,d2)
  if ca not in out:out[ca]={'pairs':0,'depth':0.,'over03':0,'area':0.}
  r=out[ca];r['pairs']+=1;r['depth']=max(r['depth'],dd);r['over03']+=dd>.3;r['area']+=a1+a2
 return {str(k):v for k,v in out.items()},set(pairs)
def main(file,label):
 raw=json.loads((p/file).read_text());P={n:(np.asarray(a.get('rotation_from_reference',a.get('rotation'))),np.asarray(a['position_cm']))for n,a in raw['pose'].items()};old=deform_skin(M22,P);q=old.copy();pr={}
 for s in 'RL':q,pr[s]=morph_side(q,s)
 before,oldpairs=classify(old);after,newpairs=classify(q)
 a=old[G];b=q[G];ee=lambda x:np.linalg.norm(x-np.roll(x,1,axis=1),axis=2);ra=ee(a);rb=ee(b);ratio=np.divide(rb,ra,out=np.ones_like(ra),where=ra>.02)
 changed=np.flatnonzero(np.linalg.norm(q-old,axis=1)>1.e-8)
 groups={}
 if label=='crest':
  saved=np.load(p/'crest-v22-low-fixed-seat-neutral-candidate.npz');assert abs(old-saved['vertices']).max()<1.e-4
  seat=np.load(p/'crest-v22-low-fixed-bucket-projected-envelope-candidate.npz');g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.0.bin')[-1]
  groups={k:saved[k]for k in saved.files if k.startswith(('wheel','pedal_','mount_'))};groups.update({k:seat[k]for k in seat.files});groups.update({k:g[k]for k in ('body','glass','roll_cage','cockpit_floor','cabin_sill_join')})
 else:
  # Formula source actual metrology; import parser from existing diagnostic.
  # No full body acceptance claim: prior known hard failures retained.
  groups={}
 hard={k:len(TriangleHash(geo,4.).intersection_pairs(q[I22]))for k,geo in groups.items()}
 changed_faces=np.flatnonzero(np.any(np.isin(G,changed),axis=1));newlocal=[(i,j)for i,j in newpairs if i in changed_faces or j in changed_faces];oldlocal=[(i,j)for i,j in oldpairs if i in changed_faces or j in changed_faces]
 def localized(pairs,t):
  d=[]
  for i,j in pairs:
   d1,a1=measure(t[i],t[j],1.);d2,a2=measure(t[j],t[i],1.);d.append(max(d1,d2))
  return dict(pairs=len(d),depth=max(d,default=0.),over03=sum(x>.3 for x in d))
 localold=localized(oldlocal,a);localnew=localized(newlocal,b)
 # Corrective deformation shape bound, NOT a clinical numeric claim.
 # Report exact local volume, sleeve distal circumference and all new
 # pair counts separately from pre-existing unrelated elbow/crotch folds.
 good=all(x['radial_scale_root']is not None and abs(x['volume_delta_pct'])<.01 and x['unchanged_boundary']for x in pr.values())and localnew['depth']<=.3 and not any(hard.values()) and float(ratio[changed_faces].max())<=2.
 out=dict(status='DIAGNOSTIC local candidate only'if good else 'REJECT',label=label,patch=pr,local_old=localold,local_new=localnew,whole_self_old=before,whole_self_new=after,new_pairs=len(newpairs-oldpairs),hard=hard,max_changed_edge_ratio=float(ratio[changed_faces].max()),max_changed_vertex_cm=float(np.linalg.norm(q-old,axis=1).max()),unchanged_bones_controls_topology=True,changed_vertex_count=len(changed),limitation='One continuous same-index anatomical junction feasibility. Reference volume is capped source patch, not true scanned tissue. Existing elbow/hip/other hard issues remain separate; no final motion or runtime asset.')
 (p/f'v22-{label}-continuous-axilla-patch-proof.json').write_text(json.dumps(out,indent=2));np.savez_compressed(p/f'v22-{label}-continuous-axilla-patch-diagnostic.npz',vertices=q,original=old,triangles=I22,changed_vertices=changed,correction=q-old)
 print(label,out['status'],'LOCAL',localold,localnew,'HARD',hard,'EDGE',out['max_changed_edge_ratio'],'MAXD',out['max_changed_vertex_cm'],flush=True)
 print('PATCH',pr,flush=True)
if __name__=='__main__':
 import argparse
 ap=argparse.ArgumentParser();ap.add_argument('case',choices=['crest','ax26']);a=ap.parse_args()
 main('crest-v22-low-fixed-seat-neutral-proof.json'if a.case=='crest'else'formula-ax26-v22-arched-neutral-proof.json',a.case)
