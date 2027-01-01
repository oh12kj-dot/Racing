"""One fixed-pose proximal shoulder corrective shape experiment.
Actual V22 canonical and saved Crest neutral (no GH/controls change).
Each sleeve ring keeps its projected section area. Actual torso boundary
determines medial clearance; area is redistributed to outer muscle sector.
No torso motion, no topology deletion, no new rig or runtime model.
"""
from road_v22_cayman_true_neutral import *
from collections import defaultdict
raw=json.loads((p/'crest-v22-low-fixed-seat-neutral-proof.json').read_text());Ps=dec(raw['pose']);v=deform_skin(M22,Ps);original=v.copy();saved=np.load(p/'crest-v22-low-fixed-seat-neutral-candidate.npz');assert abs(v-saved['vertices']).max()<1.e-4
def area(q):return .5*float(np.dot(q[:,0],np.roll(q[:,1],-1))-np.dot(q[:,1],np.roll(q[:,0],-1)))
def perimeter(q):return float(np.linalg.norm(q-np.roll(q,-1,axis=0),axis=1).sum())
def contains(q):
 # origin in actual section projected about bone line, odd ray crossings.
 a=q;b=np.roll(a,-1,axis=0);s=(a[:,1]>0)!=(b[:,1]>0);d=np.divide(-a[:,1],b[:,1]-a[:,1],out=np.zeros(len(a)),where=s);x=a[:,0]+d*(b[:,0]-a[:,0]);return bool(np.count_nonzero(s&(x>0))%2)
def raybound(t,p0):
 # exact torso outer boundary in plane preserving axial and transverse
 # coordinates; returns largest outward position, not an arbitrary offset.
 a=t[:,0,1:];b=t[:,1,1:]-a;c=t[:,2,1:]-a;q=p0[1:]-a
 det=b[:,0]*c[:,1]-b[:,1]*c[:,0];ok=abs(det)>1.e-10;u=np.divide(q[:,0]*c[:,1]-q[:,1]*c[:,0],det,out=np.zeros(len(t)),where=ok);w=np.divide(b[:,0]*q[:,1]-b[:,1]*q[:,0],det,out=np.zeros(len(t)),where=ok);good=ok&(u>=-1.e-8)&(w>=-1.e-8)&(u+w<=1.+1.e-8)
 if not good.any():return None
 x=t[:,0,0]+u*(t[:,1,0]-t[:,0,0])+w*(t[:,2,0]-t[:,0,0]);return float(max(x[good]))
def fold(s,b0):
 GH=Ps['upperarm_'+s][1];E=Ps['forearm_'+s][1];u=unit(E-GH);la=np.array([0.,-1. if s=='R'else 1.,0.]);ex=unit(la-u*(la@u));ey=unit(np.cross(u,ex));Q=np.column_stack([ex,ey,u]);tor=(original[G[tag22=='T']]-GH)@Q
 rings=[np.arange(b0+64+j*32,b0+64+(j+1)*32)for j in range(5)]
 rec=[]
 for j,ids in enumerate(rings):
  old=(original[ids]-GH)@Q;aa=area(old[:,:2]);pp=perimeter(old);r0=old.copy();need=[]
  for pt in old:
   b=raybound(tor,pt)
   # Restrict to genuine medial side of sleeve, because outer body surface
   # past a person's true shoulder attachment is not an independent limb.
   need.append(max(0.,b+.08-pt[0])if b is not None and pt[0]<0. else 0.)
  need=np.array(need)
  # Small circular physical smoothing, enforce exact direct lower bound.
  sm=np.maximum(need,.25*np.roll(need,1)+.5*need+.25*np.roll(need,-1))
  # Only contact medial fold moves; never shrink whole section.
  r0[:,0]+=sm
  # Restore exactly same signed area by redistribution on opposite exposed
  # sleeve sector. Smooth cosine-like weights, preserve axis and actual Q.
  out=np.maximum(old[:,0],0.0)**2
  if out.max()>0:out/=out.max()
  delta_area=area(r0[:,:2])-aa
  t0=r0.copy();t0[:,0]+=out;der=area(t0[:,:2])-area(r0[:,:2]);amp=-delta_area/der if abs(der)>1.e-8 else 0.
  r0[:,0]+=amp*out
  v[ids]=GH+r0@Q.T
  rec.append(dict(ring=j,axial_station=float(old[:,2].mean()),old_area=abs(aa),new_area=abs(area(r0[:,:2])),old_perimeter=pp,new_perimeter=perimeter(r0),girth_ratio=perimeter(r0)/pp,required_medial_outward_cm=float(sm.max()),outer_redistribution_cm=float(amp),max_vertex_delta=float(np.max(np.linalg.norm(r0-old,axis=1))),centroid_shift=float(np.linalg.norm(np.mean(r0-old,axis=0))),bone_axis_inside_before=contains(old[:,:2]),bone_axis_inside_after=contains(r0[:,:2]),deformed_vertices=int(np.sum(abs(r0[:,0]-old[:,0])>1.e-8))))
 # The two existing stitched bridge rows interpolate their actual exposed
 # boundary displacements to the first sleeve ring. Keep shared torso
 # boundary points fixed (no chest/torso motion).
 change=v[rings[0]]-original[rings[0]]
 for j,t in enumerate((1./3,2./3)):v[b0+j*32:b0+(j+1)*32]+=t*change
 return rec
rings={s:fold(s,b0)for s,b0 in [('R',864),('L',1504)]}
def classify(q):
 tt=q[G];out={}
 for s in 'RL':
  i=np.flatnonzero(tag22==s);j=np.flatnonzero(np.isin(tag22,['T','Rhip','Lhip','Rleg','Lleg']));pair=TriangleHash(tt[j],4.).intersection_pairs(tt[i]);ds=[]
  for a,b in pair:
   if np.intersect1d(G[i[a]],G[j[b]]).size:continue
   d1,a1=measure(tt[i[a]],tt[j[b]],1.);d2,a2=measure(tt[j[b]],tt[i[a]],1.);ds.append((max(d1,d2),a1+a2))
  out[s]=dict(pairs=len(ds),max_depth=max((x[0]for x in ds),default=0.),over03=sum(x[0]>.3 for x in ds),area=sum(x[1]for x in ds))
 return out
old=classify(original);new=classify(v)
t=v[G];t0=original[G];pairs=TriangleHash(t,4.).intersection_pairs(t);pairs0=TriangleHash(t0,4.).intersection_pairs(t0)
def strict(pa):return [(i,j)for i,j in pa if i<j and not np.intersect1d(G[i],G[j]).size]
pair_new=strict(pairs);pair_old=strict(pairs0);newset=set(pair_new)-set(pair_old)
vol=lambda q:float(np.einsum('ij,ij->i',q[G[:,0]],np.cross(q[G[:,1]],q[G[:,2]])).sum()/6.)
edges=lambda x:np.linalg.norm(x-np.roll(x,1,axis=1),axis=2);e0=edges(t0);e=edges(t);ratio=np.divide(e,e0,out=np.ones_like(e),where=e0>.02)
seat=np.load(p/'crest-v22-low-fixed-bucket-projected-envelope-candidate.npz');g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.0.bin')[-1]
groups={k:saved[k]for k in saved.files if k.startswith(('wheel','pedal_','mount_'))};groups.update({k:seat[k]for k in seat.files});groups.update({k:g[k]for k in ('body','glass','roll_cage','cockpit_floor','cabin_sill_join')})
hard={k:len(TriangleHash(geo,4.).intersection_pairs(v[I22]))for k,geo in groups.items()}
maxd=float(np.linalg.norm(v-original,axis=1).max());girth_max=max(r['girth_ratio']for x in rings.values()for r in x);girth_min=min(r['girth_ratio']for x in rings.values()for r in x);inside=all(r['bone_axis_inside_after'] for x in rings.values()for r in x if r['bone_axis_inside_before']);vol_delta=100*(vol(v)-vol(original))/vol(original)
# Accept only conservative physical envelope; no claim 4% is direct
# driving-shoulder clinical threshold (Kang/Kim arm bend supportive context).
ok=all(x['max_depth']<=.3 for x in new.values()) and not any(hard.values()) and inside and maxd<=2.0 and .98<=girth_min<=girth_max<=1.04 and abs(vol_delta)<=1.0 and float(ratio.max())<=2.
q=dict(status='DIAGNOSTIC candidate only, other motion remains'if ok else 'REJECT',rings=rings,original_overlap=old,corrected_overlap=new,full_garment_pairs_old=len(pair_old),full_garment_pairs_new=len(pair_new),new_pairs_count=len(newset),new_pair_regions=dict((str(k),int(n))for k,n in __import__('collections').Counter((tag22[i],tag22[j])for i,j in newset).items()),hard=hard,max_vertex_displacement_cm=maxd,volume_change_pct=vol_delta,girth_ratio_min=girth_min,girth_ratio_max=girth_max,all_prior_axis_containment_preserved=inside,max_edge_ratio=float(ratio.max()),unchanged_bones_and_controls=True,limitation='One mathematical volume/section-area preserving visual fold, not measured individual tissue. Conservative shape bounds, no extrapolated runtime or arbitrary per-frame mesh work.')
(p/'v22-crest-one-proximal-fold-proof.json').write_text(json.dumps(q,indent=2));np.savez_compressed(p/'v22-crest-one-proximal-fold-diagnostic.npz',vertices=v,original=original,triangles=I22,correction=v-original)
print({k:x for k,x in q.items()if k!='rings'},flush=True);print('RINGS',rings,flush=True)
