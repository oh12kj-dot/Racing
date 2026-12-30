"""Compare actual raised-neutral private native skin to the exact target, not a fitted transform."""
from pathlib import Path
import argparse, hashlib, json, struct
import numpy as np
from scipy.spatial import cKDTree
P=Path('target/driver-redesign-20261229/official-base-human-cc0').resolve()
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def stats(x):return dict(count=len(x),mean_cm=float(x.mean()),p95_cm=float(np.percentile(x,95)),max_cm=float(x.max()),over_0_3cm=int((x>.3).sum()))
def main():
    a=argparse.ArgumentParser();a.add_argument('native');args=a.parse_args();native=Path(args.native).resolve();assert native.is_relative_to(P)
    b=native.read_bytes();magic,ver,nv,ni=struct.unpack_from('<4I',b);assert (magic,ver,nv,ni)==(0x304f4343,1,21486,33444*3) and len(b)==16+12*nv+4*ni
    real=np.frombuffer(b,'<f4',count=nv*3,offset=16).reshape(-1,3).astype(float);indices=np.frombuffer(b,'<u4',count=ni,offset=16+12*nv);assert np.isfinite(real).all() and indices.max()<nv
    base=P/'single-178-clothed-official-v9-formula-raised-neutral-diagnostic.npz';target=P/'cc0-ax26-raised-neutral-visible-target.npz';pose=P/'cc0-ax26-raised-neutral-visible-pose.json'
    pins={base:'2b4b8762d78f3e3cdf3a24df6a744af60363b28c64c23b66d70f47fba75a7d3a',target:'7ef4a179e235af254348229183e4d12427920856e81dee9ebccd43213436ae77',pose:'14807c337f174febf9ebb1d062e029150951afad02f87a522d57f42e4703b87b'};assert all(sha(p)==h for p,h in pins.items())
    z=np.load(base,allow_pickle=False);t=np.load(target,allow_pickle=False);d=json.loads(pose.read_text(encoding='utf-8'))['pose'];assert list(z['morph_names'])==['CrestHipSeated15','CrestBrakeDelta','CrestGasDelta','FormulaRaisedNeutral']
    D=np.array([d[n]['rotation_from_reference'] for n in z['names']]);Q=np.array([d[n]['position_cm'] for n in z['names']]);R=z['rest_positions'];V=z['vertices'];J=z['joints'];W=z['weights']
    def skin(v):return ((np.einsum('nkij,nkj->nki',D[J],v[:,None,:]-R[J])+Q[J])*W[:,:,None]).sum(1)
    expected=skin(V+z['morph_positions'][3]);control=skin(V);assert np.max(np.abs(expected-t['vertices']))<1e-7
    used=np.unique(z['triangles']);native_used=np.unique(indices);E=expected[used];X=real[native_used];Y=control[used]
    actual=cKDTree(E).query(X)[0];reverse=cKDTree(X).query(E)[0];nomorph=cKDTree(Y).query(X)[0]
    result=dict(sample='raised-neutral',source_sha256=sha(base),source_target_sha256=sha(target),source_pose_sha256=sha(pose),native_sha256=sha(native),actual_vertices=nv,actual_triangles=ni//3,active_morphs={'FormulaRaisedNeutral':1.},native_to_expected=stats(actual),expected_to_native=stats(reverse),native_to_no_morph_negative=stats(nomorph),actual_bounds_cm=[X.min(0).tolist(),X.max(0).tolist()],source_bounds_cm=[E.min(0).tolist(),E.max(0).tolist()],passed_surface_near=bool(actual.max()<=.3 and reverse.max()<=.3),diagnostic_visual_preview_only=True,physical_endpoint_passed=False,continuous_motion_passed=False,limitation='One actual frozen native skin comparison only; ankle, FHR, full contact/controls, continuous movement and product gates are not passed.')
    out=native.with_suffix(native.suffix+'.proof.json');assert not out.exists();out.write_text(json.dumps(result,indent=2),encoding='utf8');print(json.dumps(result,indent=2));raise SystemExit(0 if result['passed_surface_near'] else 1)
if __name__=='__main__':main()
