"""Check real native, frozen Formula sample skin against its exact source.

Never marks the continuous motion, full harness, or high-angle product pass.
Native coordinates are actual parent axle-local centimeters, no fitted transform.
"""
from pathlib import Path
import argparse,hashlib,json,struct
import numpy as np
from scipy.spatial import cKDTree
P=Path('target/driver-redesign-20261229/official-base-human-cc0')
SHA='7c54542bb9b75b6c1c97241498e7ef021df078f3e0de4c70b86e4a008e670042'
REPLAY_SHA='fa3a7ac265a0c48d654da75ebae1918a9a81a81db1abf1efd41e8f554da4e6ee'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def stats(x):return dict(count=len(x),mean_cm=float(x.mean()),p95_cm=float(np.percentile(x,95)),max_cm=float(x.max()),over_0_3cm=int((x>.3).sum()))
def main():
 a=argparse.ArgumentParser();a.add_argument('native');a.add_argument('sample');a=a.parse_args();native=Path(a.native).resolve();assert native.is_relative_to(P.parent.resolve())
 b=native.read_bytes();magic,ver,nv,ni=struct.unpack_from('<4I',b);assert (magic,ver,nv,ni)==(0x304f4343,1,21486,33444*3)and len(b)==16+12*nv+4*ni
 real=np.frombuffer(b,'<f4',count=nv*3,offset=16).reshape(-1,3).astype(float);indices=np.frombuffer(b,'<u4',count=ni,offset=16+12*nv);assert np.isfinite(real).all()and indices.max()<nv
 zp=P/'single-178-clothed-official-v9-formula-signed-diagnostic.npz';rp=P/'formula-signed-native-exact-replay.json';assert sha(zp)==SHA and sha(rp)==REPLAY_SHA
 z=np.load(zp,allow_pickle=False);m=json.loads(rp.read_text(encoding='utf-8'));assert m['diagnostic_exact_samples_only'] is True and m['continuous_motion_passed'] is False
 assert list(z['names'])==m['bone_names'] and list(z['morph_names'])==m['complete_morph_names'] and np.array_equal(z['rest_positions'],m['rest_positions_cm'])
 s=m['samples'][a.sample];active=s['active_morphs'];assert active['FormulaHipSeatedNeutral']==active['FormulaUpperNeutral']==1 and len(active)==(2 if a.sample=='neutral' else 3) and all(w==1. for w in active.values())
 D=np.array([s['pose'][n]['rotation_from_reference'] for n in z['names']]);Q=np.array([s['pose'][n]['position_cm'] for n in z['names']]);R=z['rest_positions'];V=z['vertices'];J=z['joints'];W=z['weights'];delta=z['morph_positions'];weights=np.array([active.get(n,0.)for n in z['morph_names']])
 def skin(v):return ((np.einsum('nkij,nkj->nki',D[J],v[:,None,:]-R[J])+Q[J])*W[:,:,None]).sum(1)
 expected=skin(V+np.einsum('m,mvc->vc',weights,delta));control=skin(V);used=np.unique(z['triangles']);native_used=np.unique(indices);E=expected[used];X=real[native_used];Y=control[used]
 actual=cKDTree(E).query(X)[0];reverse=cKDTree(X).query(E)[0];nomorph=cKDTree(Y).query(X)[0]
 result=dict(sample=a.sample,degree=s['degrees'],source_sha256=SHA,replay_sha256=REPLAY_SHA,native_sha256=hashlib.sha256(b).hexdigest(),actual_vertices=nv,actual_triangles=ni//3,active_morphs=active,native_to_expected=stats(actual),expected_to_native=stats(reverse),native_to_no_morph_negative=stats(nomorph),source_morph_vs_off_same_vertex=stats(np.linalg.norm(expected[used]-control[used],axis=1)),actual_bounds_cm=[X.min(0).tolist(),X.max(0).tolist()],source_bounds_cm=[E.min(0).tolist(),E.max(0).tolist()],passed_surface_near=bool(actual.max()<=.3 and reverse.max()<=.3),continuous_motion_passed=False,limitation='Native CPU skin surface comparison only for one frozen pose. No continuous, high angle, full harness or product claim.')
 out=native.with_suffix(native.suffix+'.proof.json');assert not out.exists();out.write_text(json.dumps(result,indent=2),encoding='utf8');print(json.dumps(result,indent=2));raise SystemExit(0 if result['passed_surface_near'] else 1)
if __name__=='__main__':main()
