"""Bounded Supra backrest refinement from actual five observed native skins."""
from road_supra_mounted_seat import *
import hashlib

def main():
    p=Path.cwd()/'target/driver-redesign-20261229'
    fp=p/'RoadSupraMoldedSeatCandidate.inl';src=fp.read_text();installed=Path('ue/Source/RaceSpectator/RoadSupraMoldedSeat.inl')
    assert fp.read_bytes()==installed.read_bytes(), 'stale candidate'
    H=np.array([-28.,-37.,42.35]);S=rot_y(-10.)
    old=read_grid(src,'SupraMoldedBack');g=(old-H)@S+H
    static=np.load(p/'road-supra-mounted-static-skins.npy',mmap_mode='r');legs=np.load(p/'road-supra-mounted-moving-leg-skins.npy',mmap_mode='r')
    folder=p/'runtime-road-supra-mounted-actual';names=['neutral','brake','gas','negative','positive']
    actual=[load_skin(folder/f'cockpit.txt.skin-export-supra-{name}.bin') for name in names]
    assert all(len(s)==34668 for s in actual)
    lo=old.reshape(-1,3).min(0)-[9,2,2];hi=old.reshape(-1,3).max(0)+[6,2,2]
    arr=[crop(np.asarray(static).reshape(-1,3,3),lo,hi),crop(np.asarray(legs).reshape(-1,3,3),lo,hi)]+[crop(s,lo,hi) for s in actual]
    union=dedup(np.concatenate(arr));local=(union-H)@S+H
    body=TriangleHash(union,3.);lb=TriangleHash(local,3.)
    d=S@np.array([-1.,0,0]);v,i=closed_grid(old,d,3.5);tt=v[i];oh=TriangleHash(tt,3.)
    initial=[len(oh.intersection_pairs(s)) for s in actual];print('actual before',initial,'merged relevant triangles',len(union),flush=True)
    new,_,rec=seat_mesh(g,0,3.5,lb,local,1.0)
    new=lower_lipschitz(new,0,1.1)
    delta=g[:,:,0]-new[:,:,0];neww=(new-H)@S.T+H;V,I=closed_grid(neww,d,3.5);tri=V[I]
    nh=TriangleHash(tri,3.);actual_after=[len(nh.intersection_pairs(s)) for s in actual]
    _,parts=load_export(p/'runtime-road-v2-fit-export-null/cockpit.txt.fit-export.00.bin');newtrim,_=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.)
    changed=np.argwhere(delta>1e-6);region=g[delta>1e-6]
    # Adjacent mount interface begins at local Z87; preserve all its geometry.
    mount_delta=float(delta[g[:,:,2]>=87.-1.e-5].max())
    proof=dict(source_sha256=hashlib.sha256(fp.read_bytes()).hexdigest(),native_before=dict(zip(names,initial)),native_after=dict(zip(names,actual_after)),union_triangles=len(union),static_samples=len(static),moving_leg_samples=len(legs),native_samples=len(actual),combined_crossings=len(body.intersection_pairs(tri)),hard_crossings=len(hard.intersection_pairs(tri)),max_relief_cm=float(delta.max()),changed_nodes=len(changed),changed_local_bounds=[region.min(0).tolist(),region.max(0).tolist()] if len(region) else [],mount_interface_delta_cm=mount_delta,max_adjacent_step_cm=float(max(abs(np.diff(new[:,:,0],axis=0)).max(),abs(np.diff(new[:,:,0],axis=1)).max())),analysis=rec,actual_support_before=[support(s,tt,H,'Back') for s in actual],actual_support_after=[support(s,tri,H,'Back') for s in actual])
    # Original mounts stay fixed. Verify the five new actual skins against them.
    # Original upper bridge face at z87 embeds 2.8cm into 3.5cm padding.
    # Rearward pad displacement increases its exposed front interface by at most
    # the proven mount_delta, leaving at least 0.7-mount_delta cm of foam cover.
    mount_text=(p/'RoadSupraMoldedSeatMounts.inl').read_text()
    assert mount_text==(Path('ue/Source/RaceSpectator/RoadSupraMoldedSeatMounts.inl')).read_text()
    proof['mount_actual_crossings']={}
    for name in ('BaseRails','UpperBridge','HeadPosts'):
        vals=re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search('SupraMolded'+name+r'Triangles\[\]=\{(.*?)\};',mount_text,re.S)[1])
        mt=np.asarray(vals,dtype=float).reshape(-1,3,3)
        mh=TriangleHash(mt,3.)
        proof['mount_actual_crossings'][name]=[len(mh.intersection_pairs(s)) for s in actual]
    proof['minimum_original_bridge_foam_cover_cm']=.7-mount_delta
    print({k:v for k,v in proof.items() if k not in ('actual_support_before','actual_support_after')},'support before/after',[(q['face_area_cm2'],r['face_area_cm2']) for q,r in zip(proof['actual_support_before'],proof['actual_support_after'])],flush=True)
    (p/'road-supra-native-seatback-refinement-proof.json').write_text(json.dumps(proof,indent=2))
    if any(actual_after) or proof['combined_crossings'] or proof['hard_crossings'] or proof['minimum_original_bridge_foam_cover_cm']<.5 or any(any(v) for v in proof['mount_actual_crossings'].values()) or delta.max()>1.0:return
    if any(q['face_area_cm2']<0.8*r['face_area_cm2'] for q,r in zip(proof['actual_support_after'],proof['actual_support_before'])):return
    t='\n'+'\n'.join('    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in neww.reshape(-1,3))+'\n'
    text=re.sub(r'(SupraMoldedBackSurface\[\]=\{).*?(\};)',lambda m:m[1]+t+m[2],src,count=1,flags=re.S)
    (p/'RoadSupraMoldedSeatNativeRefinedCandidate.inl').write_text(text)
if __name__=='__main__':main()

