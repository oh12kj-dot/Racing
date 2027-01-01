"""GT-R real post-telescope/pedal turn: build one upper back envelope from
three actual complete V17 skin exports, two earlier actual captures and six
prior static source states. Current lower pad/buckle and steering/cushion
unchanged; original reference and native reports retained.
"""
from road_molded_seat import *
from road_gtr_operator_molded_back import dedup
from road_gtr_operator_full_static import readgrids

def main():
 p=Path('target/driver-redesign-20261229');oldfiles=sorted((p/'runtime-road-seat-exact-skin').glob('cockpit.txt.skin-export-gtr-*.bin'));files=sorted((p/'runtime-road-gtr-m2-loaded-skin').glob('cockpit.txt.skin-export-gtr-*.bin'));live=[load_skin(f) for f in files];earlier=[load_skin(f) for f in oldfiles];extra=np.load(p/'road-gtr-new-operator-static-skins.npy',mmap_mode='r');assert len(live)==3 and len(earlier)==2 and extra.shape==(6,34668,3,3);skins=[*live,*earlier,*extra];H=np.array([-18.,-38.,44.0355]);dy=H[1];src=(p/'RoadGtrOperatorMoldedBack.inl').read_text();tag='GtrMoldedBack';nr,nc=map(int,re.search(tag+r'Rows=(\d+), '+tag+r'Cols=(\d+)',src).groups());old=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(tag+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,ix=closed_grid(old,[-1,0,0],4.);oldmesh=v[ix];seats=readgrids(p);ms=(p/'RoadGtrOperatorUpperBridge.inl').read_text();bridge=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',ms)]).reshape(-1,3,3);baselines=[dict(file=f.name,back=len(TriangleHash(s,3.).intersection_pairs(oldmesh)),bridge=len(TriangleHash(s,3.).intersection_pairs(bridge)),head=len(TriangleHash(s,3.).intersection_pairs(seats['Head']))) for f,s in zip(files,live)];print('Native baseline reconstruction',baselines,flush=True);assert [r['back']+r['bridge']+r['head'] for r in baselines]==[0,0,72]
 # Actual old back localized upper shoulder/neck, use full geometric envelope
 # clipped only by provably disjoint bounding box; preserve lower source exact.
 lo=oldmesh.reshape(-1,3).min(0)-[4.,.5,.5];hi=oldmesh.reshape(-1,3).max(0)+[.5,.5,.5];clip=lambda s:s[np.all(s.max(1)>=lo,axis=1)&np.all(s.min(1)<=hi,axis=1)];union=dedup(np.concatenate([clip(s) for s in skins]).astype(np.float32));body=TriangleHash(union,2.5);rear=TriangleHash(union[:,:,[2,1,0]],2.5);_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.06.bin');hard=TriangleHash(merged(parts,(1,2,3)),5.);Y=old[:,:,1];Z=old[:,:,2];xold=old[:,:,0];cap=xold.copy();
 for i,j in np.ndindex(Y.shape):
  if Z[i,j]<78.:continue
  q=rear.vertical_hits(Z[i,j],Y[i,j]);q=q[(q>lo[0])&(q<hi[0])]
  if len(q):cap[i,j]=min(cap[i,j],min(q)-.10)
 # Smooth an independently measured LOCAL relief, not the whole anchor.
 # Zero outside the affected upper area; keep lower/buckle geometry bitwise.
 relief=np.maximum(xold-cap,0.);delta=relief.copy()
 for _ in range(28):
  a=np.pad(delta,1,mode='edge');avg=(a[1:-1,:-2]+a[1:-1,2:]+a[:-2,1:-1]+a[2:,1:-1])/4;delta=np.maximum(relief,.70*avg);delta[Z<78.]=0.
 g=old.copy();g[:,:,0]-=delta;g,t,rec=seat_mesh(g,0,4.,body,union,1.25);print('initial constrained',rec,flush=True)
 # Coupled exact faces plus monotone slope bound, still no lower change.
 import heapq
 val=g[:,:,0].copy();v,ix=closed_grid(g,[-1,0,0],4.);t=v[ix];q=body.intersection_pairs(t);d=np.zeros(nr*nc)
 for a,b in q:
  dd=pair_relief(t[a],union[b],0)+.06
  for k in ix[a]%(nr*nc):d[k]=max(d[k],dd)
 rec['projected_remaining_pairs']=len(q);rec['projected_extra_cm']=float(d.max())
 if float(d.max())<=.3:val-=d.reshape(nr,nc)
 heap=[(float(val[i,j]),i,j) for i,j in np.ndindex(val.shape)];heapq.heapify(heap)
 while heap:
  x,i,j=heapq.heappop(heap)
  if x>val[i,j]+1e-10:continue
  for a,b in ((i-1,j),(i+1,j),(i,j-1),(i,j+1)):
   if not(0<=a<nr and 0<=b<nc):continue
   y=x+1.20*float(np.linalg.norm(g[i,j,1:]-g[a,b,1:]));
   if val[a,b]>y+1e-10:val[a,b]=y;heapq.heappush(heap,(y,a,b))
 g[:,:,0]=val;v,ix=closed_grid(g,[-1,0,0],4.);t=v[ix];h=TriangleHash(t,3.);newcounts=[len(h.intersection_pairs(s)) for s in skins];hardhit=len(hard.intersection_pairs(t));bridgeH=TriangleHash(bridge,3.);bridgecounts=[len(bridgeH.intersection_pairs(s)) for s in skins];bridgehard=len(hard.intersection_pairs(bridge));oldmount=len(bridgeH.intersection_pairs(oldmesh));newmount=len(bridgeH.intersection_pairs(t));
 def support(s,t0):
  v,ix=np.unique(s.reshape(-1,3),axis=0,return_inverse=True);ix=ix.reshape(-1,3);sel=(abs(v[:,1]-dy)<=13)&(v[:,0]<H[0]-5)&(v[:,2]>=H[2])&(v[:,2]<92.);ids=np.where(sel)[0];h=TriangleHash(t0,3.);near=np.zeros(len(v),dtype=bool)
  for i in ids:
   q=v[i];j=h.query(q-2.,q+2.)
   if len(j):near[i]=float(point_surface_dist(q[None,:],t0[j])[0])<=.3
  tt=v[ix[np.all(near[ix],axis=1)]];return float(np.linalg.norm(np.cross(tt[:,1]-tt[:,0],tt[:,2]-tt[:,0]),axis=1).sum()/2.) if len(tt) else 0.
 areas=[[support(s,oldmesh),support(s,t)] for s in [*live,*earlier]];dif=xold-g[:,:,0];report=dict(native_baseline=baselines,remaining_union=len(body.intersection_pairs(t)),body_counts=newcounts,hard=hardhit,lower_unchanged=bool(np.array_equal(g[Z<78.],old[Z<78.])),max_rearward_cm=float(dif.max()),mean_rearward_cm=float(dif.mean()),max_forward_cm=float(-dif.min()),nodes_gt_0_1=int(np.sum(dif>.1)),max_step_cm=float(max(abs(np.diff(val,axis=0)).max(),abs(np.diff(val,axis=1)).max())),old_new_actual_support_cm2=areas,bridge_unchanged=dict(body_counts=bridgecounts,hard=bridgehard,old_back_overlap=oldmount,new_back_overlap=newmount),projection=rec,files=[f.name for f in files],limitations='Three actual new exact full skin frames + two earlier actual + six static source reconstructed. Existing upper bridge retained if clear and physically attached. No UE test, no runtime claim.')
 print('FINAL',report,flush=True);(p/'road-gtr-actual-upper-back-proof.json').write_text(json.dumps(report,indent=2));
 if any(newcounts) or hardhit or any(bridgecounts) or bridgehard or not (newmount>0 and report['lower_unchanged']) or min(a[1] for a in areas)<10.:return
 lines=['// GT-R actual loaded full-skin upper back correction; replace only GtrMoldedBack.',f'static constexpr int32 GtrMoldedBackRows={nr}, GtrMoldedBackCols={nc};','static constexpr double GtrMoldedBackThickness=4.0;','static const FVector GtrMoldedBackDirection=FVector(-1,0,0);','static const FVector GtrMoldedBackSurface[]={']+['    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in g.reshape(-1,3)]+['};'];(p/'RoadGtrActualUpperBack.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
