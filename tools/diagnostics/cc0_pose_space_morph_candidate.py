"""Encode the validated Crest corrective as mesh-rest position deltas.

One pose-specific morph candidate on the *same* 178 cm body, no new model.
Invert the exact weighted rotation operator at the actual pose; exact
reconstruction and conditioning are recorded. It is not a global pose-space
blend domain, final vehicle gate, or runtime import.
"""
from pathlib import Path
import hashlib,json
import numpy as np
from road_v2_geometry import SkinModel,deform_skin

def model(z):
    return SkinModel(z['vertices'],z['triangles'],z['joints'],z['weights'],tuple(z['names']),z['rest_positions'],tuple(z['parent_names']),z['materials'] if 'materials' in z.files else np.zeros(len(z['triangles']),int))

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    shape=p/'single-178-clothed-official-studio-v3.npz';body=p/'official-male-178-topological-bind-final-v3.npz';corrected=p/'cc0-crest-continuous-hip-outward15-material-diagnostic.npz';pose=p/'cc0-crest-continuous-final-absolute-pose.json';lineage=p/'cc0-cuff-following-elastic-hem.npz'
    z=np.load(shape,allow_pickle=False);B=np.load(body,allow_pickle=False);Q=np.load(corrected,allow_pickle=False);C=np.load(lineage,allow_pickle=False)
    M=model(z);N=model(B)
    raw=json.loads(pose.read_text())['pose'];P={n:(np.array(a['rotation_from_reference']),np.array(a['position_cm']))for n,a in raw.items()}
    assert set(P)==set(M.names) and M.names==N.names and np.array_equal(M.rest_positions,N.rest_positions)
    base=deform_skin(M,P);neutral_LBS=deform_skin(N,P)
    delta_nude=Q['vertices']-neutral_LBS
    assert np.max(abs(delta_nude[~Q['affected_mask']]))<1e-9
    orig=C['original_vertex_ids'];i=np.flatnonzero((orig>=0)&Q['affected_mask'][np.maximum(orig,0)])
    assert len(i)>300
    assert np.array_equal(M.vertices[i],C['vertices'][i]) # studio changes only upper panel / gear untouched
    delta=np.zeros_like(base);delta[i]=delta_nude[orig[i]]
    target=base+delta
    # Weighted linear rotation for mesh-rest position delta. Translation cancels.
    rot=np.asarray([P[n][0]for n in M.names])
    A=np.einsum('nk,nkij->nij',M.weights[i],rot[M.joints[i]])
    singular=np.linalg.svd(A,compute_uv=False)
    assert singular[:,-1].min()>.03,'LBS inverse unstable: cannot encode this pose faithfully'
    morph=np.zeros_like(M.vertices);morph[i]=np.linalg.solve(A,delta[i,...,None])[...,0]
    rec=np.zeros_like(base);rec[i]=np.einsum('nij,nj->ni',A,morph[i])
    err=float(np.linalg.norm(rec-delta,axis=1).max());assert err<1e-6
    # Check full skin evaluation through exactly saved morph, not only analytic
    # equality. Unaffected coordinates and source controls remain bit exact.
    K=SkinModel(M.vertices+morph,M.triangles,M.joints,M.weights,M.names,M.rest_positions,M.parent_names,M.materials)
    actual=deform_skin(K,P);err2=float(np.linalg.norm(actual-target,axis=1).max());assert err2<1e-6
    data={k:z[k]for k in z.files};data.update(morph_positions=morph[None],morph_names=np.array(['CrestHipSeated15']),actual_pose_positions=target,affected_morph_vertices=i)
    out=p/'single-178-clothed-studio-crest-hip-morph-candidate.npz';proof=out.with_suffix('.json')
    assert not out.exists()and not proof.exists();np.savez_compressed(out,**data)
    sh=lambda q:hashlib.sha256(q.read_bytes()).hexdigest()
    res=dict(source_sha256=sh(shape),nude_corrective_sha256=sh(corrected),pose_sha256=sh(pose),output_sha256=sh(out),affected_vertices=len(i),unchanged_vertices=len(base)-len(i),
             condition_max=float(np.max(singular[:,0]/singular[:,-1])),singular_min=float(singular[:,-1].min()),max_mesh_rest_morph_delta_cm=float(np.linalg.norm(morph,axis=1).max()),max_actual_pose_delta_cm=float(np.linalg.norm(delta,axis=1).max()),
             reconstruction_error_cm=err,full_actual_skin_reconstruction_error_cm=err2,
             limitation='Single exact measured pose only; no model adoption, no claim of interpolation with other car poses/angles.')
    proof.write_text(json.dumps(res,indent=2));print(json.dumps(res))
if __name__=='__main__':main()
