"""Replace only verified V7 helmet vertices with V9 curvature-continuous HP7 reference shape.
One model; exact source identity, no nearest mapping, all pressure morphs untouched.
"""
from pathlib import Path
import hashlib,json,numpy as np
from road_v2_geometry import SkinModel,deform_skin
p=Path('target/driver-redesign-20261229/official-base-human-cc0')
S={'single-178-clothed-official-revised-v7.npz':'d2e74ee2b942924451d9ab25ffb8f33f8c39e6de65d3086a2d562c7eacbda642','helmet-studio-realstyle-v6-gear.npz':'5901bb352dadf032f35bef799ff3ac7054299ec0917eec6ae9e4dc5d92e8df21','helmet-studio-realstyle-v9-gear.npz':'2a8e2cae5d032e318803a02677d527c4aae8de8aa2cfec852b3063ded97e0b1e'}
sha=lambda q:hashlib.sha256(q.read_bytes()).hexdigest()
for n,h in S.items():assert sha(p/n)==h,n
V,H0,H1=[np.load(p/n,allow_pickle=False)for n in S]
assert set(H0.files)==set(H1.files)
for k in H0.files:
 if k!='vertices':assert np.array_equal(H0[k],H1[k]),k
mask=np.isin(H0['materials'],[2,6,7]);ii=np.unique(H0['triangles'][mask]);a=len(V['body_source_vertex_ids']);b=a+len(ii)
assert np.array_equal(V['vertices'][a:b],H0['vertices'][ii]);assert np.array_equal(V['joints'][a:b],H0['joints'][ii]);assert np.array_equal(V['weights'][a:b],H0['weights'][ii]);assert np.array_equal(V['triangles'][np.isin(V['materials'],[2,6,7])],np.searchsorted(ii,H0['triangles'][mask])+a)
assert np.count_nonzero(V['morph_positions'][:,a:])==0
D={k:V[k]for k in V.files};D['vertices']=V['vertices'].copy();D['vertices'][a:b]=H1['vertices'][ii]
# Same previously validated exact neutral absolute pose, update derived diagnostic positions only for changed vertices.
P=json.loads((p/'cc0-crest-continuous-final-absolute-pose.json').read_text())['pose'];P={n:(np.array(x['rotation_from_reference']),np.array(x['position_cm']))for n,x in P.items()}
m0=SkinModel(V['vertices'],V['triangles'],V['joints'],V['weights'],tuple(V['names']),V['rest_positions'],tuple(V['parent_names']),V['materials']);m1=SkinModel(D['vertices'],V['triangles'],V['joints'],V['weights'],tuple(V['names']),V['rest_positions'],tuple(V['parent_names']),V['materials'])
delta=deform_skin(m1,P)-deform_skin(m0,P);assert np.max(abs(delta[:a]))==0 and np.max(abs(delta[b:]))==0
D['actual_pose_positions']=V['actual_pose_positions']+delta;ids=np.flatnonzero(np.linalg.norm(D['vertices']-V['vertices'],axis=1)>1e-12);assert len(ids)==3226 and ids.min()>=a and ids.max()<b
for k in V.files:
 if k not in ('vertices','actual_pose_positions'):assert np.array_equal(D[k],V[k]),k
out=p/'single-178-clothed-official-revised-v9.npz';pr=out.with_suffix('.json');assert not out.exists() and not pr.exists()
np.savez_compressed(out,**D);pr.write_text(json.dumps(dict(inputs=S,output_sha256=sha(out),head_vertex_range=[a,b],changed_vertices=len(ids),all_other_arrays_exact=True,three_morph_arrays_exact=True,limitation='Reshaped helmet only, validated independent geometry source; native import and motion proof remain separate.'),indent=2));print(pr.read_text())
