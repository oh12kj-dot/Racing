"""Combine one calibrated clothed adult and physically corrected protection.

The diagnostic assembly is deliberately separate from game assets. Rig, base
anatomy and source UV/source-faithful equipment are exact. The current hip
pose-space deformation and final vehicle fit are still separate release gates.
"""
from pathlib import Path
import hashlib,json
import numpy as np

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    a=p/'official-male-clothed-body-first-v3.npz';b=p/'official-male-clothed-body-first-v3-ankle-cuff-bind.npz';c=p/'cc0-cuff-following-elastic-hem.npz';d=p/'official-male-gear-final-boot-entry-v3.npz'
    A=np.load(a,allow_pickle=False);B=np.load(b,allow_pickle=False);C=np.load(c,allow_pickle=False);G=np.load(d,allow_pickle=False)
    out=p/'single-178-clothed-official-candidate-v3.npz';proof=out.with_suffix('.json')
    assert not out.exists() and not proof.exists()
    n=len(A['vertices']);k=len(A['triangles'])
    for key in ('names','parent_names','rest_positions','canonical_component_axes'):
        assert np.array_equal(A[key],B[key]) and np.array_equal(A[key],C[key]) and np.array_equal(A[key],G[key])
    assert np.array_equal(A['vertices'],B['vertices']) and np.array_equal(A['triangles'],B['triangles']) and np.array_equal(A['triangles'],C['triangles'][:k])
    ankle=np.flatnonzero(np.any(A['joints']!=B['joints'],axis=1)|np.any(A['weights']!=B['weights'],axis=1))
    cuffs=np.flatnonzero(np.any(A['vertices']!=C['vertices'][:n],axis=1)|np.any(A['joints']!=C['joints'][:n],axis=1)|np.any(A['weights']!=C['weights'][:n],axis=1))
    assert not np.intersect1d(ankle,cuffs).size
    j=C['joints'].copy();w=C['weights'].copy();j[ankle]=B['joints'][ankle];w[ankle]=B['weights'][ankle]
    body_uv=C['triangle_uv'].copy()
    # New narrow wrist-hem topology only: permit non-degenerate local UV patch
    # instead of trying to stretch the original naked hand chart. The glove
    # source itself and every original clothing UV remain untouched.
    R=dict(zip(C['names'],C['rest_positions']));T=C['vertices'][C['triangles'][k:]]
    for i,t in enumerate(T,k):
        s='R'if t.mean(0)[1]<0 else 'L';O=R['hand_'+s];axis=(O-R['forearm_'+s]);axis/=np.linalg.norm(axis);u=np.cross(axis,[1,0,0]);u/=np.linalg.norm(u);v=np.cross(axis,u)
        q=t-O;xy=q@np.column_stack([u,v]);theta=np.unwrap(np.arctan2(xy[:,1],xy[:,0]));rho=np.linalg.norm(xy,axis=1)
        uv=np.column_stack([theta/(2*np.pi),rho*.1])
        if abs(np.linalg.det(uv[1:]-uv[0]))<1e-8:
            uv[:,1]=(q@axis)*.1
        # If all three coincide in projection, use actual triangle dimensions.
        if abs(np.linalg.det(uv[1:]-uv[0]))<1e-8:
            e=t[1]-t[0];e/=np.linalg.norm(e);normal=np.cross(e,t[2]-t[0]);normal/=np.linalg.norm(normal);side=np.cross(normal,e)
            uv=(t-t[0])@np.column_stack([e,side])*.1
        body_uv[i]=uv
    v=np.concatenate([C['vertices'],G['vertices']]);f=np.concatenate([C['triangles'],G['triangles']+len(C['vertices'])]);m=np.r_[C['materials'],G['materials']]
    uv=np.concatenate([body_uv,G['uv'][G['triangles']]])
    data=dict(vertices=v,triangles=f,triangle_uv=uv,joints=np.concatenate([j,G['joints']]),weights=np.concatenate([w,G['weights']]),materials=m,rest_positions=A['rest_positions'],canonical_component_axes=A['canonical_component_axes'],names=A['names'],parent_names=A['parent_names'])
    assert len(f)<40000 and len(data['names'])==50
    np.savez_compressed(out,**data)
    sha=lambda q:hashlib.sha256(q.read_bytes()).hexdigest()
    pr=dict(source_sha256=[sha(q)for q in (a,b,c,d)],output_sha256=sha(out),ankle_only_weight_rows=len(ankle),wrist_only_modified_rows=len(cuffs),wrist_hem_added_faces=len(C['triangles'])-k,body_faces=len(C['triangles']),gear_faces=len(G['triangles']),total_faces=len(f),joint_count=len(A['names']),clothing_source_uv_prefix_exact=True,new_hem_uv_physical_chart=True,
        limitation='Actual single neutral model diagnostic, not runtime adoption. Deep hip corrective, vehicle motion/fit, visualization and performance gate pending.')
    proof.write_text(json.dumps(pr,indent=2));print(json.dumps(pr))
if __name__=='__main__':main()
