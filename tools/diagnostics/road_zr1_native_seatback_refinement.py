"""ZR1 actual native localized backrest refinement, upper/lower exact prior union."""
from road_db11_smooth_transition import *
import hashlib
def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');H=np.array([-22.,-35.,42.85])
 fp=p/'RoadZR1CompactMountedSeatCandidate.inl';active=Path('ue/Source/RaceSpectator/RoadZR1CompactMountedSeat.inl');src=fp.read_text();assert fp.read_bytes()==active.read_bytes(),'stale seat'
 mt=p/'RoadZR1CompactMountedSeatMountCandidate.inl';assert mt.read_bytes()==Path('ue/Source/RaceSpectator/RoadZR1CompactMountedSeatMount.inl').read_bytes()
 ns=['neutral','brake','gas','negative','positive'];folder=p/'runtime-road-zr1-mounted-actual';actual=[load_skin(folder/f'cockpit.txt.skin-export-zr1-{n}.bin') for n in ns];meshes={};pref='ZR1Molded'
 for n in ('Cushion','Back','Head'):
  g=read_grid(src,pref+n);d=[0,0,-1] if n=='Cushion' else [-1,0,0];t=float(re.search(pref+n+r'Thickness=([0-9.]+)',src)[1]);v,i=closed_grid(g,d,t);meshes[n]=v[i]
 mtarr=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',mt.read_text()),dtype=float).reshape(-1,3,3);_,ix=closed_grid(np.zeros((5,5,3)),[0,0,-1],1.);meshes['Rails']=mtarr[:4*len(ix)];meshes['HeadPosts']=mtarr[4*len(ix):];assert len(meshes['HeadPosts'])==192
 before={}
 for n,t in meshes.items():
  h=TriangleHash(t,3.);before[n]=[len(h.intersection_pairs(s)) for s in actual];print(n,before[n],flush=True)
 if any(any(before[k]) for k in before if k!='Back'):
  (p/'zr1-native-seatback-refinement-proof.json').write_text(json.dumps(dict(before=before,failed='unexpected non-back fixed part collision'),indent=2));return
 old=read_grid(src,pref+'Back')
 raw=np.load(p/'zr1-fullbody-lower-clock-skins.npy',mmap_mode='r');low=np.load(p/'zr1-compact-wall-mounted-full-lower-skins.npy',mmap_mode='r');names=np.array(m.names)[m.joints];lower=['pelvis']+[a+'_'+s for s in ('R','L') for a in ('thigh','shin','foot')];mask=np.any(np.any((m.weights>0)&np.isin(names,lower),axis=1)[m.triangles],axis=1);assert low.shape[0]==78 and low.shape[1]==mask.sum();upper=np.asarray(raw[:,m.triangles[~mask]])
 lo=old.reshape(-1,3).min(0)-[9,2,2];hi=old.reshape(-1,3).max(0)+[6,2,2];crop=lambda t:t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)]
 union=dedup(np.concatenate([crop(s) for s in [*upper,*low,*actual]]));bh=TriangleHash(union,3.);new,t,rec=seat_mesh(old,0,3.5,bh,union,1.);new=lower_lipschitz(new,0,1.2)
 # Reproduce the previously measured 32 residual only. Direct exact face
 # projection on the impacted front cells plus adjacent vertices; no
 # iterative retreat. The normal X depth constraint is solved over the
 # entire convex projected triangle intersection, not its sampled vertices.
 v,i=closed_grid(new,[-1,0,0],3.5);t=v[i];remain=bh.intersection_pairs(t);N=new.shape[0]*new.shape[1];nodes=np.unique(i[np.unique(remain[:,0])]%N);front=i[np.max(i,axis=1)<N];sel=front[np.any(np.isin(front,nodes),axis=1)]
 dd=np.zeros(N);pairs_count=0
 for face in sel:
  a=v[face];lo0=a.min(0);hi0=a.max(0);lo0[0]-=1.;hi0[0]+=.085;aa=a[:,1:];pa=np.column_stack([aa,np.ones(3)]);m0=0.
  if abs(np.linalg.det(pa))<1e-10:continue
  for j in bh.query(lo0,hi0):
   b=union[j];bb=b[:,1:];pb=np.column_stack([bb,np.ones(3)])
   if abs(np.linalg.det(pb))<1e-10:continue
   poly=clip_polygon(aa,bb)
   if not len(poly):continue
   z=np.column_stack([poly,np.ones(len(poly))])@(np.linalg.solve(pa,a[:,0])-np.linalg.solve(pb,b[:,0]));m0=max(m0,float(z.max())+.085);pairs_count+=1
  dd[face]=np.maximum(dd[face],m0)
 new[:,:,0]-=dd.reshape(new.shape[:2]);new=lower_lipschitz(new,0,1.2);d=old[:,:,0]-new[:,:,0];v,i=closed_grid(new,[-1,0,0],3.5);t=v[i];nh=TriangleHash(t,3.)
 rec['exact_residual_projected_cell_constraint']=dict(previous_remaining=len(remain),affected_nodes=len(nodes),projected_front_cells=len(sel),projected_pairs=pairs_count,max_extra_relief_cm=float(dd.max()))
 _,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');trim=np.load(p/'zr1-trim-profile-fit-part2.npy');hard=TriangleHash(np.concatenate([parts[1],trim,parts[3]]),4.);ph=TriangleHash(meshes['HeadPosts'],3.);region=old[d>1e-6];after=[len(nh.intersection_pairs(s)) for s in actual]
 result=dict(source_sha256=hashlib.sha256(fp.read_bytes()).hexdigest(),before=before,after=after,union_triangles=len(union),body=len(bh.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),max_relief_cm=float(d.max()),changed_nodes=int(len(region)),changed_bounds=[region.min(0).tolist(),region.max(0).tolist()] if len(region) else [],max_adjacent_step_cm=float(max(abs(np.diff(new[:,:,0],axis=0)).max(),abs(np.diff(new[:,:,0],axis=1)).max())),post_back_attachment_before=len(ph.intersection_pairs(meshes['Back'])),post_back_attachment_after=len(ph.intersection_pairs(t)),post_head_attachment=len(ph.intersection_pairs(meshes['Head'])),analysis=rec,actual_support_before=[support(s,meshes['Back'],H,'Back') for s in actual],actual_support_after=[support(s,t,H,'Back') for s in actual],upper_states=len(upper),lower_states=len(low),native_states=len(actual))
 result['braking_note']='Actual forward body lean leaves the backrest; bilateral glute support and mount/seat unchanged. No false forced back contact.';print({k:v for k,v in result.items() if 'support' not in k},'support',[(a['face_area_cm2'],b['face_area_cm2'])for a,b in zip(result['actual_support_before'],result['actual_support_after'])],flush=True);(p/'zr1-native-seatback-refinement-proof.json').write_text(json.dumps(result,indent=2))
 if any(after) or result['body'] or result['hard'] or d.max()>1. or not result['post_back_attachment_after'] or not result['post_head_attachment']:return
 if any(b['face_area_cm2']<.8*a['face_area_cm2'] for n,a,b in zip(ns,result['actual_support_before'],result['actual_support_after']) if n!='brake'):return
 txt='\n'+'\n'.join('    FVector('+','.join(f'{z:.7f}' for z in x)+'),'for x in new.reshape(-1,3))+'\n';out=re.sub(r'(ZR1MoldedBackSurface\[\]=\{).*?(\};)',lambda m:m[1]+txt+m[2],src,count=1,flags=re.S);(p/'RoadZR1CompactMountedSeatNativeRefinedCandidate.inl').write_text(out)
if __name__=='__main__':main()

