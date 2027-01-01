"""GT-R full pelvis/thigh mixed-skin cushion redesign over actual loaded and
pedal operation envelope. Only cushion: known torso/head/steering unchanged.
Exact active pedal/park ray proof reused, not a full runtime claim.
"""
from road_molded_seat import *
from road_knee_clearance import parse_pose
from road_exact_glove_fit import skin_subset

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;log=(p/'runtime-road-seat-operator-final/cockpit.txt.gtr-turn').read_text();Q,poses,err=parse_pose(log,rest);H=np.array([-18.,-38.,44.0355]);pitch=float(re.search('inertial_pitch_deg=('+NUM+r')',log)[1]);ly=float(re.search('load_y=('+NUM+r')',log)[1]);roll=np.clip(-ly*.12,-1.8,1.8);B=rot_y(-pitch)@axis_rot([1.,0.,0.],-roll);P=H+rest['spine_lower'];up=lambda n:P+B@(rest[n]-rest['spine_lower']);poses['pelvis']=(np.eye(3),H+rest['pelvis']);poses.update({n:(B,up(n)) for n in ('spine_lower','spine_upper','chest')});roots=[float(np.linalg.norm(up('clavicle_'+s)-poses['clavicle_'+s][1])) for s in ('R','L')];assert max(roots)<.005
 # All mixed pelvis and thigh weights of both sides, not independently
 # selected leg-only triangles. Static excluded neck is > actual z87cm.
 names=np.array(m.names);lower=['pelvis','spine_lower','spine_upper','chest']+[n+'_'+s for s in ('R','L') for n in ('thigh','shin','foot')];known=np.sum(np.isin(names[m.joints],lower)*m.weights,axis=1)>.99999;dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];lm=np.all(known[m.triangles],axis=1);tri=m.triangles[lm];ii,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);print('mixed lower triangles',len(tri),flush=True)
 p0=json.loads((p/'road-gtr-pedal-local-coupled-proof.json').read_text());R=np.asarray(p0['park']['ankle']);
 def lowerpose(A):
  ps=dict(poses)
  for side,V in (('R',R),('L',np.asarray(A))):
   a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=poses[a][1];k,ang=chain(hip,V,np.array([0.,-.12 if side=='R' else .12,1.]),43.5,43.);ps[a]=(align(rest[b]-rest[a],k-hip),hip);ps[b]=(align(rest[c]-rest[b],V-k),k);ps[c]=(np.eye(3),V)
  return skin_subset(m,ii,ps)[ix]
 src=(p/'RoadGtrMoldedSeatCandidate.inl').read_text();tag='GtrMoldedCushion';nr,nc=map(int,re.search(tag+r'Rows=(\d+), '+tag+r'Cols=(\d+)',src).groups());old=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(tag+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,ix0=closed_grid(old,[0,0,-1],2.5);mesh=v[ix0];lo=mesh.reshape(-1,3).min(0)-np.array([.5,.5,3.]);hi=mesh.reshape(-1,3).max(0)+np.array([.5,.5,3.]);clip=lambda t:t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)]
 live=[load_skin(f) for f in sorted((p/'runtime-road-seat-exact-skin').glob('cockpit.txt.skin-export-gtr-*.bin'))];extra=np.load(p/'road-gtr-new-operator-static-skins.npy',mmap_mode='r');prior=[clip(s) for s in [*live,*extra]];rows=p0['active']+p0['transfer'];A=[np.asarray(r['ankle']) for r in rows];gas=float(re.search('gas_input=('+NUM+r')',log)[1]);A.append(np.array([51.121203514452+(51.571015663019-51.121203514452)*gas,-28.9,29.652634218281]));A=np.unique(np.asarray(A),axis=0);new=[clip(lowerpose(a)) for a in A];print('unique lower paths',len(A),'cropped triangles',[len(t) for t in new[:3]],flush=True)
 # Exact lower candidate union (crop only mathematically disjoint triangles).
 # Deduplicate unchanged triangles from static pelvis and legs across states.
 alltri=np.concatenate([*prior,*new]).astype(np.float32);u=alltri.reshape(-1,9);_,ind=np.unique(np.ascontiguousarray(u).view(np.dtype((np.void,u.dtype.itemsize*9))).ravel(),return_index=True);union=alltri[ind];body=TriangleHash(union,2.5);orig=body.intersection_pairs(mesh);print('union',len(union),'old crossing',len(orig),flush=True)
 # Preserve authored fixed buckle notch X/Y and original continuous profile;
 # compute limit from true lowest occupant skin on each original grid column,
 # uniformly unchanged everywhere not constrained by that local envelope.
 X=old[:,:,0];Y=old[:,:,1];cap=old[:,:,2].copy()
 for i,j in np.ndindex(X.shape):
  q=body.vertical_hits(X[i,j],Y[i,j]);q=q[(q>=lo[2])&(q<hi[2])]
  if len(q):cap[i,j]=min(cap[i,j],min(q)-.10)
 g=old.copy();g[:,:,2]=smooth_shape(old[:,:,2],cap,40);g[:,:,2]=np.minimum(g[:,:,2],old[:,:,2]);
 # Exact projected full-cell face constraints across all occupancy, not one
 # sample or one triangle. Local support is preserved in all unconstrained nodes.
 gg,t,rec=seat_mesh(g,2,2.5,body,union,1.75);print('projected',rec,flush=True)
 # Monotone 1.10 slope bound across actual grid; no new bolster discontinuity.
 import heapq
 val=gg[:,:,2].copy();heap=[(float(val[i,j]),i,j) for i,j in np.ndindex(val.shape)];heapq.heapify(heap)
 while heap:
  z,i,j=heapq.heappop(heap)
  if z>val[i,j]+1e-10:continue
  for a,b in ((i-1,j),(i+1,j),(i,j-1),(i,j+1)):
   if not(0<=a<nr and 0<=b<nc):continue
   zz=z+1.10*np.linalg.norm(gg[i,j,:2]-gg[a,b,:2])
   if val[a,b]>zz+1e-10:val[a,b]=zz;heapq.heappush(heap,(float(zz),a,b))
 gg[:,:,2]=val;v,ix0=closed_grid(gg,[0,0,-1],2.5);t=v[ix0];remaining=body.intersection_pairs(t);h=TriangleHash(t,2.5);_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.06.bin');hard=TriangleHash(merged(parts,(1,2,3)),5.);hardhit=len(hard.intersection_pairs(t));print('final residual',len(remaining),'hard',hardhit,flush=True)
 def support(s,mesh):
  v,ix=np.unique(s.reshape(-1,3),axis=0,return_inverse=True);ix=ix.reshape(-1,3);sel=(abs(v[:,1]+38)<=13)&(v[:,2]<H[2])&(v[:,0]>H[0]-15)&(v[:,0]<H[0]+23);hh=TriangleHash(mesh,3.);near=np.zeros(len(v),dtype=bool)
  for i in np.where(sel)[0]:
   q=v[i];j=hh.query(q-2,q+2)
   if len(j):near[i]=float(point_surface_dist(q[None,:],mesh[j])[0])<=.3
  tt=v[ix[np.all(near[ix],axis=1)]];return float(np.linalg.norm(np.cross(tt[:,1]-tt[:,0],tt[:,2]-tt[:,0]),axis=1).sum()/2.) if len(tt) else 0.
 oldsupport=[[support(s,mesh),support(s,t)] for s in live];newlast=lowerpose(np.array([51.121203514452+(51.571015663019-51.121203514452)*gas,-28.9,29.652634218281]));newsupport=support(newlast,t);report=dict(clavicle_root_error=roots,source_mixed_triangles=len(tri),unique_operating_states=len(A),initial_union_crossings=len(orig),remaining=len(remaining),hard=hardhit,max_rear_relief_cm=float((old[:,:,2]-gg[:,:,2]).max()),changed_nodes=int(np.count_nonzero(abs(old[:,:,2]-gg[:,:,2])>1e-8)),prior_actual_support_cm2=oldsupport,new_actual_gas_support_cm2=newsupport,projected=rec,limitations='Actual full old neutral/brake + six source static prior, exact source mixed pelvis/thigh pose of new controls over 21+21 pressures and 3x21 path sample anchors. Current actual turn head unknown, but all excluded neck/head reference starts >87cm (seat max ~39). Actual native check required.')
 if len(remaining):
  a=t[remaining[:,0]].reshape(-1,3);b=union[remaining[:,1]].reshape(-1,3);report['residual_bounds']=[a.min(0).tolist(),a.max(0).tolist(),b.min(0).tolist(),b.max(0).tolist()]
 (p/'road-gtr-mixed-lower-cushion-proof.json').write_text(json.dumps(report,indent=2));print(report,flush=True)
 if len(remaining) or hardhit or min(q[1] for q in oldsupport)<10. or newsupport<10.:return
 lines=['// GT-R mixed pelvic skin envelope correction; replace only GtrMoldedCushion.',f'static constexpr int32 GtrMoldedCushionRows={nr}, GtrMoldedCushionCols={nc};','static constexpr double GtrMoldedCushionThickness=2.5;','static const FVector GtrMoldedCushionDirection=FVector(0,0,-1);','static const FVector GtrMoldedCushionSurface[]={']+['    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in gg.reshape(-1,3)]+['};'];(p/'RoadGtrMixedLowerCushion.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
