from pathlib import Path
import hashlib,json,numpy as np
p=Path('target/driver-redesign-20261229/official-base-human-cc0')
sh=lambda f:hashlib.sha256(f.read_bytes()).hexdigest()
sources={
 'official-male-clothed-body-first-slim-waist-v3.npz':'e9ab504d6a92517add8c512a8b87f376dea84b3594f0e75e263807ef2ae3f29f',
 'cc0-cuff-following-elastic-hem.npz':'00ec0a3f1710101d165c67f606f438618577710603034874a6e05710d36a40f7',
 'single-178-clothed-official-revised-v6.npz':'8a761f7241be41410f1cff0678fadebedf6b8ac228b1890098a6f8d0a8ac73ae',
 'cc0-crest-slim-pedal-relative-morph-targets.npz':'9a0424db31958eaa3e5df5f223b8de0bb73cc51572ae02903f4d1e2886f714a7'}
for f,h in sources.items():assert sh(p/f)==h,(f,'SHA changed')
A,C,V,M=[np.load(p/f,allow_pickle=False)for f in sources]
assert len(A['vertices'])==3691 and len(C['original_vertex_ids'])==3783 and len(V['body_source_vertex_ids'])==5800 and len(V['vertices'])==19753
for k in ('names','parent_names','rest_positions','canonical_component_axes'):assert np.array_equal(A[k],C[k]) and np.array_equal(A[k],V[k])
ids=V['affected_morph_vertices'];assert len(ids)==509 and len(np.unique(ids))==509 and np.all(ids<5800)
ci=V['body_source_vertex_ids'][ids];assert np.all(ci<3783);nude=C['original_vertex_ids'][ci];assert np.all(nude>=0)and len(np.unique(nude))==509
orig=A['original_vertex_ids'];lookup={}
for k in nude:
 rr=np.flatnonzero(orig==k);assert len(rr)==1;lookup[k]=rr[0]
rows=np.array([lookup[k]for k in nude])
assert np.array_equal(A['vertices'][rows],V['vertices'][ids]) and np.array_equal(A['joints'][rows],V['joints'][ids]) and np.array_equal(A['weights'][rows],V['weights'][ids])
assert np.array_equal(C['joints'][ci],V['joints'][ids]) and np.array_equal(C['weights'][ci],V['weights'][ids])
for label in ('neutral','brake','gas'):
 affect=np.flatnonzero(np.linalg.norm(M[label],axis=1)>1e-10)
 assert np.array_equal(np.sort(rows),affect),(label,'affected row-set differs')
assert np.array_equal(V['morph_positions'][0,ids],M['neutral'][rows])
mask=np.ones(len(V['vertices']),bool);mask[ids]=False;assert np.count_nonzero(V['morph_positions'][0,mask])==0
morph=np.zeros((3,len(V['vertices']),3));morph[0]=V['morph_positions'][0]
morph[1,ids]=M['brake'][rows]-M['neutral'][rows];morph[2,ids]=M['gas'][rows]-M['neutral'][rows]
assert np.max(abs((morph[0]+morph[1])[ids]-M['brake'][rows]))<1e-12
assert np.max(abs((morph[0]+morph[2])[ids]-M['gas'][rows]))<1e-12
assert not np.count_nonzero(morph[:,mask])
result={k:V[k]for k in V.files};result['morph_positions']=morph;result['morph_names']=np.array(['CrestHipSeated15','CrestBrakeDelta','CrestGasDelta'])
out=p/'single-178-clothed-official-revised-v7.npz';pr=out.with_suffix('.json');assert not out.exists()and not pr.exists()
np.savez_compressed(out,**result);Z=np.load(out,allow_pickle=False)
unchanged=[k for k in V.files if k not in ('morph_positions','morph_names')]
assert all(np.array_equal(V[k],Z[k])for k in unchanged)
proof=dict(sources=sources,output_sha256=sh(out),vertices=len(V['vertices']),morph_names=Z['morph_names'].tolist(),affected_vertices=509,source_garment_rows=rows.tolist(),cuff_rows=ci.tolist(),merged_rows=ids.tolist(),original_nude_ids=nude.tolist(),neutral_exact=True,unaffected_exact_zero=True,unchanged_all_arrays=unchanged,brake_reconstruct_max_cm=float(np.max(abs((morph[0]+morph[1])[ids]-M['brake'][rows]))),gas_reconstruct_max_cm=float(np.max(abs((morph[0]+morph[2])[ids]-M['gas'][rows]))),weighting='neutral=1, brake_delta=actual normalized brake, gas_delta=actual normalized throttle, additive relative correction',limitation='Exact merged geometry unchanged; no native import/export or actual steering/dynamic playback claim.')
pr.write_text(json.dumps(proof,indent=2));print(out,proof['output_sha256'],proof['morph_names'],proof['brake_reconstruct_max_cm'],proof['gas_reconstruct_max_cm'])
