"""Assemble the one revised adult, modern helmet and actual thin race shoes.

Preserve the validated slim body/cuff and grip, replace only old protection
materials 2/6/7 and 4/5. Encode the exact single measured Crest pose corrective
as a rest-space morph on this one asset, with explicit rest provenance.
"""
from pathlib import Path
import argparse,hashlib,json
import numpy as np
from road_v2_geometry import SkinModel,deform_skin

def model(z):
    return SkinModel(z['vertices'],z['triangles'],z['joints'],z['weights'],tuple(z['names']),z['rest_positions'],tuple(z['parent_names']),z['materials'] if 'materials' in z else np.zeros(len(z['triangles']),int))

def assemble():
    ap=argparse.ArgumentParser();ap.add_argument('--helmet',required=True);ap.add_argument('--shoes',required=True);ap.add_argument('--output',required=True);a=ap.parse_args()
    assert all(Path(x).name==x and x.endswith('.npz') for x in (a.helmet,a.shoes,a.output))
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    garment=p/'single-178-clothed-official-slim-waist-v3.npz';head=p/a.helmet;shoe=p/a.shoes
    source=p/'official-male-178-slim-waist-v3.npz';target=p/'cc0-crest-slim-continuous-hip-outward15-material-diagnostic.npz';pose=p/'cc0-crest-continuous-final-absolute-pose.json';lineage=p/'cc0-cuff-following-elastic-hem.npz'
    A=np.load(garment,allow_pickle=False);H=np.load(head,allow_pickle=False);B=np.load(shoe,allow_pickle=False);N=np.load(source,allow_pickle=False);Q=np.load(target,allow_pickle=False);C=np.load(lineage,allow_pickle=False)
    for k in ('names','parent_names','rest_positions','canonical_component_axes'):
        assert np.array_equal(A[k],H[k]) and np.array_equal(A[k],B[k]) and np.array_equal(A[k],N[k])
    out=p/a.output;proof=out.with_suffix('.json')
    assert not out.exists()and not proof.exists()
    V=[];F=[];U=[];J=[];W=[];M=[];counts={};offset=0;source_body_ids=[]
    for label,d,ms in [('garment_and_gloves',A,[0,1,3]),('helmet',H,[2,6,7]),('shoes',B,[4,5])]:
        mask=np.isin(d['materials'],ms);f=d['triangles'][mask];ids,inv=np.unique(f,return_inverse=True)
        V.append(d['vertices'][ids]);J.append(d['joints'][ids]);W.append(d['weights'][ids]);F.append(inv.reshape(-1,3)+offset);M.append(d['materials'][mask])
        U.append(d['triangle_uv'][mask] if 'triangle_uv'in d.files else d['uv'][f])
        counts[label]=dict(vertices=len(ids),faces=len(f))
        if label=='garment_and_gloves':source_body_ids=ids.copy()
        offset+=len(ids)
    v=np.concatenate(V);f=np.concatenate(F);j=np.concatenate(J);w=np.concatenate(W);m=np.concatenate(M);u=np.concatenate(U)
    names=tuple(A['names']);parents=tuple(A['parent_names']);rest=A['rest_positions']
    data=dict(vertices=v,triangles=f,joints=j,weights=w,materials=m,triangle_uv=u,names=A['names'],parent_names=A['parent_names'],rest_positions=rest,canonical_component_axes=A['canonical_component_axes'],body_source_vertex_ids=source_body_ids)
    assert len(f)<40000 and len(names)==50
    # Actual measured hip deformation delta uses source identity, not nearest
    # new geometry. All other gear/cloth remain exact. New material-only
    # split vertices are in the upper arm, outside the hip corrective.
    P={n:(np.array(a['rotation_from_reference']),np.array(a['position_cm']))for n,a in json.loads(pose.read_text())['pose'].items()}
    M0=SkinModel(v,f,j,w,names,rest,parents,m);base=deform_skin(M0,P);N0=model(N);d_nude=Q['vertices']-deform_skin(N0,P)
    assert np.max(abs(d_nude[~Q['affected_mask']]))<1e-8
    orig=C['original_vertex_ids'];high=len(orig)
    ids=np.flatnonzero(source_body_ids<high);oi=orig[source_body_ids[ids]]
    keep=(oi>=0)&Q['affected_mask'][np.maximum(oi,0)]
    ids=ids[keep];oi=oi[keep]
    assert len(ids)>300
    delta=np.zeros_like(base);delta[ids]=d_nude[oi]
    R=np.asarray([P[n][0]for n in names]);op=np.einsum('nk,nkij->nij',w[ids],R[j[ids]])
    singular=np.linalg.svd(op,compute_uv=False);assert singular[:,-1].min()>.03
    morph=np.zeros_like(v);morph[ids]=np.linalg.solve(op,delta[ids,:,None])[...,0]
    posed=deform_skin(SkinModel(v+morph,f,j,w,names,rest,parents,m),P)
    err=float(np.linalg.norm(posed-base-delta,axis=1).max());assert err<1e-6
    data.update(morph_positions=morph[None],morph_names=np.array(['CrestHipSeated15']),actual_pose_positions=posed,affected_morph_vertices=ids)
    np.savez_compressed(out,**data)
    sh=lambda q:hashlib.sha256(q.read_bytes()).hexdigest()
    result=dict(sources={x.name:sh(x)for x in (garment,head,shoe,source,target,pose)},output_sha256=sh(out),groups=counts,triangles=len(f),vertices=len(v),bones=50,morph_vertices=len(ids),morph_condition_max=float((singular[:,0]/singular[:,-1]).max()),actual_pose_reconstruction_error_cm=err,
        limitation='Single measured morphology and one exact Crest corrective; actual vehicle controls, other car poses, LOD/performance and runtime adoption remain later gates.')
    proof.write_text(json.dumps(result,indent=2));print(json.dumps(result))
if __name__=='__main__':assemble()
