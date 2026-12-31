"""Retain the proved original collision-free palm/wrist and correct only pad
directions that are geometrically reachable by a rigid root swing. One joint
batch, no tuning. Full hand/wheel validation rejects any incomplete result."""
from pathlib import Path
s=Path(__file__).with_name('correct_thumb_anatomical_pad_target.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('before=measure(X)')])
thumb_corrected=Y.copy()
# Undo the unvalidated wrist movement introduced by local snapping, while
# preserving every relative joint and the corrected thumb geometry.
old_wrist=rot[wrist]@r[wrist]+trans[wrist];Q=H@rot[wrist].T
base_rot=Q@rr;base_trans=(tt-old_wrist)@Q.T+W
def skin(Rm,Tm):return np.einsum('nk,nki->ni',weights,np.einsum('nkij,nj->nki',Rm[j],v)+Tm[j])
base=skin(base_rot,base_trans)
assert np.max(np.linalg.norm(base-(thumb_corrected-old_wrist)@Q.T-W,axis=1))<.0001
assert measure(base)['wheel_pairs']==0 and measure(base)['self_pairs']==0
targets=json.loads((D/'cc0-connected-R-hand-actual-wheel-pad-targets.json').read_text())
Rnew=base_rot.copy();Tnew=base_trans.copy();proposals={}
for label,src in zip(labels,s_labels):
    ids=[names.index(f'{src}_{k}_R') for k in (1,2,3)]
    pad=int(targets[label]['new_pad_vertex']);p=base[pad];q,gap=nearest(p);goal=q+unit(p-q)*.1
    root=base_rot[ids[0]]@r[ids[0]]+base_trans[ids[0]]
    u=unit(p-root);w=unit(goal-root);axis=np.cross(u,w);theta=float(np.arctan2(np.linalg.norm(axis),u@w))
    radial_error=float(abs(np.linalg.norm(goal-root)-np.linalg.norm(p-root)))
    # No root swing can correct a radial mismatch. That digit requires a
    # real distal articulation, not near-any-vertex or another large swing.
    applied=bool(radial_error<=.2)
    if applied:
        S=Rotation.from_rotvec(unit(axis)*theta).as_matrix()
        for i in ids:
            Rnew[i]=S@base_rot[i];Tnew[i]=S@(base_trans[i]-root)+root
    proposals[label]={'pad_index':pad,'base_gap_cm':gap,'minimum_radial_mismatch_cm':radial_error,'required_swing_deg':float(np.degrees(theta)),'applied':applied}
candidate=skin(Rnew,Tnew)
def check_pose(V):
    m=measure(V);hits=wh.intersection_pairs(V[f]);m['wheel_crossing_hand_regions']=dict(Counter(face_labels[i] for i,k in hits))
    m['pads']={}
    for label,src in zip(labels,s_labels):
        pad=int(targets[label]['new_pad_vertex']);p=V[pad];q,gap=nearest(p)
        faces=V[f[np.any(f==pad,axis=1)]]
        normal=unit(np.cross(faces[:,1]-faces[:,0],faces[:,2]-faces[:,0]).sum(0))
        m['pads'][label]={'rubber_gap_cm':gap,'pad_normal_toward_rubber_dot':float(normal@unit(q-p))}
    m['accepted']=bool(m['wheel_pairs']==0 and m['self_pairs']==0 and all(x['rubber_gap_cm']<=.3 and x['pad_normal_toward_rubber_dot']>0 for x in m['pads'].values()))
    return m
before=check_pose(X);anchor=check_pose(base);after=check_pose(candidate)
out={'scope':'Reinstated measured original palm anchor. One simultaneous geometrically derived swing batch. No trial tuning; all other digit articulation is retained. Anatomical pad clearance/direction, full wheel and self intersections are separate gates.','wrist_restore_cm':float(np.linalg.norm(W-old_wrist)),'wrist_restore_deg':float(np.degrees(Rotation.from_matrix(Q).magnitude())),'proposals':proposals,'previous':before,'restored_anchor':anchor,'candidate':after,'seconds':round(time.monotonic()-start,3)}
(t/'whole-grip-anchor-and-pad-gate.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'whole-grip-anchor-and-pad-gate.npz',vertices=candidate,restored_anchor_vertices=base,original_vertices=X,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
for n,m in [('previous',before),('restored_anchor',anchor),('candidate',after)]:print(n,'wheel',m['wheel_pairs'],'self',m['self_pairs'],'pads',m['pads'],'accepted',m['accepted'])
print('proposal',proposals,'seconds',out['seconds'])
