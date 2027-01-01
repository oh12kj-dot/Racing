"""Compare retained old grip and new source skeleton, then one ring finger
retarget using old measured angular targets rather than copying joint locations.
Keep existing original wrist anchor and other hand joints unchanged."""
from pathlib import Path
s=Path(__file__).with_name('correct_whole_grip_anchor_and_pad_gate.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('assert measure(base)')])
from formula_cc0_wheel_anchored_trajectory import P0 as oldpose, REF, AXES
from anatomical_hand_grip_gate import anatomical_pad_metrics
angle=lambda a,b:float(np.degrees(np.arccos(np.clip(unit(a)@unit(b),-1,1))))
comparison={}
for k,lab in enumerate(labels[:4]):
    ns=[f'finger_{k}_{i}_R' for i in (1,2,3)]
    olddirs=[oldpose[n][0]@AXES[n][:,0] for n in ns]
    oldmet=oldpose[ns[0]][1]-oldpose['hand_R'][1]
    ids=[names.index(n) for n in ns]
    mats=[posed(mapping[i][1]) for i in ids]
    newdirs=[C@m[:3,1] for m in mats]
    newmet=C@(mats[0][:3,3]-posed(mapping[wrist][1])[:3,3])
    comparison[lab]={'old_wrist_to_mcp_cm':float(np.linalg.norm(REF[ns[0]]-REF['hand_R'])),'new_wrist_to_mcp_cm':float(np.linalg.norm(r[ids[0]]-r[wrist])),'old_proximal_middle_lengths_cm':np.linalg.norm(np.diff([REF[n] for n in ns],axis=0),axis=1).tolist(),'new_proximal_middle_lengths_cm':np.linalg.norm(np.diff(r[ids],axis=0),axis=1).tolist(),'old_bends_deg':[angle(oldmet,olddirs[0]),angle(olddirs[0],olddirs[1]),angle(olddirs[1],olddirs[2])],'new_bends_deg':[angle(newmet,newdirs[0]),angle(newdirs[0],newdirs[1]),angle(newdirs[1],newdirs[2])]}
# Convert fixed restored wrist transform into Blender metre/right-handed coordinates.
S=np.eye(4);S[:3,:3]=C@Q@C;S[:3,3]=C@(W-Q@old_wrist)*.01
ids=[names.index(f'finger_1_{i}_R') for i in (1,2,3)]
cs=[mapping[i][0] for i in ids];parent=S@posed(B[cs[0]]['parent'])
Rnew=base_rot.copy();Tnew=base_trans.copy();joints=[];prev=None
wrist_b=C@W*.01
for ix,(i,n,target) in enumerate(zip(ids,cs,comparison['ring']['old_bends_deg'])):
    m=parent@np.linalg.inv(rest(B[n]['parent']))@rest(n)
    ref=unit(m[:3,3]-wrist_b) if ix==0 else prev
    y=m[:3,1];zaxis=m[:3,2]
    # Exact positive local flexion solving ref . (cos(a)*Y+sin(a)*Z)=cos(target).
    aa=float(ref@y);bb=float(ref@zaxis);rho=float(np.hypot(aa,bb))
    phi=float(np.arctan2(bb,aa));value=np.cos(np.radians(target))/max(rho,1e-12)
    if abs(value)>1:raise ValueError(f'old angular target outside corrected hinge plane {n}')
    a0=np.arccos(np.clip(value,-1,1));options=[a for sign in (-1,1) for turn in (-1,0,1) if 0<=(a:=phi+sign*a0+turn*2*np.pi)<=np.radians(110)]
    if not options:raise ValueError(f'no positive anatomical flexion to old target {n}')
    flex=min(options)
    m[:3,:3]=m[:3,:3]@Rotation.from_rotvec([flex,0.,0.]).as_matrix()
    parent=m;prev=m[:3,1]
    delta=m@np.linalg.inv(rest(n));Rnew[i]=C@delta[:3,:3]@C;Tnew[i]=C@delta[:3,3]*100
    joints.append({'joint':n,'added_local_flexion_deg':float(np.degrees(flex)),'achieved_bend_deg':angle(ref,prev),'target_deg':target})
V=skin(Rnew,Tnew)
targets=json.loads((D/'cc0-connected-R-hand-actual-wheel-pad-targets.json').read_text())
padids={name:int(targets[name]['new_pad_vertex']) for name in labels}
def metrics(Y):
 m=measure(Y);m['pads']=anatomical_pad_metrics(Y,f,rubber,padids);pairs=wh.intersection_pairs(Y[f]);m['wheel_pairs_by_hand_region']=dict(Counter(face_labels[i] for i,k in pairs));return m
before=metrics(base);after=metrics(V)
out={'scope':'One old angular retarget on anatomically revised ring finger. No copied old joint positions or hand size. Fixed wrist; other digits unchanged. A visible bend is not proof of a valid grip.','comparison':comparison,'retarget_joints':joints,'before':before,'after':after,'seconds':round(time.monotonic()-start,3)}
(t/'old-new-finger-bend-comparison.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'ring-old-angle-retarget.npz',vertices=V,base=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print(json.dumps({'comparison':comparison,'retarget':joints,'before_ring':before['pads']['ring'],'after_ring':after['pads']['ring'],'before_wheel':before['wheel_pairs'],'after_wheel':after['wheel_pairs'],'after_self':after['self_pairs'],'after_regions':after['wheel_pairs_by_hand_region'],'seconds':out['seconds']},indent=1))
