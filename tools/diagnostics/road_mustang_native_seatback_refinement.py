"""Localized Mustang seatback from measured seven actual native poses and prior exact union."""
from road_db11_smooth_transition import *
import hashlib
def main():
 p=Path('target/driver-redesign-20261229');fp=p/'RoadMustangLowMountedSeatCandidate.inl';src=fp.read_text();active=Path('ue/Source/RaceSpectator/RoadMustangLowMountedSeat.inl');assert active.read_bytes()==fp.read_bytes(),'stale seat source'
 H=np.array([-28.,-37.,42.35]);pref='MustangLowMolded';ns=['neutral','brake','gas','hold','negative','positive','return'];folder=p/'runtime-road-mustang-safe2-actual';actual=[load_skin(folder/f'cockpit.txt.skin-export-mustang-{n}.bin') for n in ns]
 parts={}
 for name in ('Cushion','Back','Head'):
  g=read_grid(src,pref+name);d=[0,0,-1] if name=='Cushion' else [-1,0,0];thick=float(re.search(pref+name+r'Thickness=([0-9.]+)',src)[1]);v,i=closed_grid(g,d,thick);parts[name]=v[i]
 for name in ('BaseRails','UpperBridge','HeadPosts'):
  t=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pref+name+r'Triangles\[\]=\{(.*?)\};',src,re.S)[1]),dtype=float).reshape(-1,3,3);parts[name]=t
 before={}
 for n,t in parts.items():
  h=TriangleHash(t,3.);before[n]=[len(h.intersection_pairs(s)) for s in actual];print(n,before[n],flush=True)
 if any(any(before[k]) for k in before if k!='Back'):
  print('non-back part unexpectedly crosses; stop targeted candidate',flush=True);(p/'road-mustang-native-seatback-refinement-proof.json').write_text(json.dumps(dict(before=before,failed='unexpected non-back part'),indent=2));return
 old=read_grid(src,pref+'Back');lo=old.reshape(-1,3).min(0)-[9,2,2];hi=old.reshape(-1,3).max(0)+[6,2,2];crop=lambda t:t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)]
 full=np.load(p/'road-mustang-mounted-static-skins.npy',mmap_mode='r');moving=np.load(p/'road-mustang-mounted-moving-lower-skins.npy',mmap_mode='r');park=np.load(p/'road-mustang-clutch-ready-mixed-skins.npy',mmap_mode='r');arr=[crop(np.asarray(t).reshape(-1,3,3)) for t in (full,moving,park)]+[crop(s) for s in actual];union=dedup(np.concatenate(arr));bh=TriangleHash(union,3.)
 # One exact normal relief, preserve old source lateral shape and support.
 new,_,rec=seat_mesh(old,0,4.,bh,union,1.0);new=lower_lipschitz(new,0,1.2);delta=old[:,:,0]-new[:,:,0];v,i=closed_grid(new,[-1,0,0],4.);t=v[i];nh=TriangleHash(t,3.);after=[len(nh.intersection_pairs(s)) for s in actual]
 _,g=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.02.bin');hard=TriangleHash(merged(g,(1,2,3)),5.);mountdelta=float(delta[old[:,:,2]>=84.-1e-5].max());region=old[delta>1e-6]
 result=dict(source_hash=hashlib.sha256(fp.read_bytes()).hexdigest(),before=before,after=after,combined_crossings=len(bh.intersection_pairs(t)),hard_crossings=len(hard.intersection_pairs(t)),exact_static_states=len(full),exact_moving_states=len(moving),exact_park_states=len(park),actual_native=len(actual),union_triangles=len(union),max_relief_cm=float(delta.max()),changed_nodes=len(region),changed_bounds=[region.min(0).tolist(),region.max(0).tolist()] if len(region) else [],max_bridge_interface_delta_cm=mountdelta,minimum_original_bridge_foam_cover_cm=1.5-mountdelta,max_adjacent_step_cm=float(max(abs(np.diff(new[:,:,0],axis=0)).max(),abs(np.diff(new[:,:,0],axis=1)).max())),analysis=rec,actual_support_before=[support(s,parts['Back'],H,'Back') for s in actual],actual_support_after=[support(s,t,H,'Back') for s in actual])
 print({k:v for k,v in result.items() if 'support' not in k},'support area',[(a['face_area_cm2'],b['face_area_cm2'])for a,b in zip(result['actual_support_before'],result['actual_support_after'])],flush=True);(p/'road-mustang-native-seatback-refinement-proof.json').write_text(json.dumps(result,indent=2))
 if any(after) or result['combined_crossings'] or result['hard_crossings'] or delta.max()>1.0 or result['minimum_original_bridge_foam_cover_cm']<.5:return
 if any(b['face_area_cm2']<.8*a['face_area_cm2'] for a,b in zip(result['actual_support_before'],result['actual_support_after'])):return
 txt='\n'+'\n'.join('    FVector('+','.join(f'{q:.7f}' for q in x)+'),' for x in new.reshape(-1,3))+'\n';newsrc=re.sub(r'(MustangLowMoldedBackSurface\[\]=\{).*?(\};)',lambda m:m[1]+txt+m[2],src,count=1,flags=re.S);(p/'RoadMustangLowMountedSeatNativeRefinedCandidate.inl').write_text(newsrc)
if __name__=='__main__':main()
