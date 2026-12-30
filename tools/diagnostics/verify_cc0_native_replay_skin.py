"""One exact Development Crest skin proof, no UE launch.

Read native CPU morph-aware dump (in actual parent Seat-local frame) and compare
with the frozen v9 source's six recorded/control-proof absolute bone transforms.
Bidirectional vertex nearest-neighbour is robust to UE's extra UV/material seam
splits but does not prove triangle adjacency or physics. The no-morph negative
control distinguishes actual executed morph skin from weights merely requested.
"""
from pathlib import Path
import argparse,json,hashlib,struct
import numpy as np
from scipy.spatial import cKDTree
p=Path('target/driver-redesign-20261229/official-base-human-cc0')
def stats(x):
    return dict(count=len(x),mean_cm=float(x.mean()),p95_cm=float(np.percentile(x,95)),
        max_cm=float(x.max()),over_0_3cm=int((x>.3).sum()))
def main():
    ap=argparse.ArgumentParser();ap.add_argument('native');ap.add_argument('sample',choices=['neutral','brake','gas','brake_mid','gas_mid','overlap1532']);a=ap.parse_args()
    native=Path(a.native).resolve()
    assert native.is_relative_to(p.parent.resolve())
    b=native.read_bytes();magic,ver,nv,ni=struct.unpack_from('<4I',b)
    assert (magic,ver,nv)==(0x304f4343,1,21486) and ni%3==0 and len(b)==16+12*nv+4*ni
    real=np.frombuffer(b,'<f4',count=nv*3,offset=16).reshape(-1,3).astype(float)
    indices=np.frombuffer(b,'<u4',count=ni,offset=16+12*nv)
    assert np.isfinite(real).all() and indices.max()<nv
    z=np.load(p/'single-178-clothed-official-revised-v9.npz',allow_pickle=False)
    samples=json.loads((p/'cc0-crest-native-diagnostic-replay.json').read_text(encoding='utf8'))['samples']
    s=samples[a.sample];D=np.array([s['pose'][n]['rotation_from_reference'] for n in z['names']])
    Q=np.array([s['pose'][n]['position_cm'] for n in z['names']]);R=z['rest_positions']
    assert list(z['morph_names'])==['CrestHipSeated15','CrestBrakeDelta','CrestGasDelta']
    P=z['vertices'];M=z['morph_positions'];J=z['joints'];W=z['weights']
    def skin(v):return ((np.einsum('nkij,nkj->nki',D[J],v[:,None,:]-R[J])+Q[J])*W[:,:,None]).sum(1)
    expected=skin(P+M[0]+s['pressure_brake']*M[1]+s['pressure_gas']*M[2])
    control=skin(P)
    used=np.unique(z['triangles']);native_used=np.unique(indices)
    E=expected[used];X=real[native_used];Y=control[used]
    actual=cKDTree(E).query(X)[0];reverse=cKDTree(X).query(E)[0];nomorph=cKDTree(Y).query(X)[0]
    # Distinct surface proximity rather than claiming exact point identity.
    result=dict(sample=a.sample,source_sha256=hashlib.sha256((p/'single-178-clothed-official-revised-v9.npz').read_bytes()).hexdigest(),
        native_sha256=hashlib.sha256(b).hexdigest(),pressure_brake=s['pressure_brake'],pressure_gas=s['pressure_gas'],
        actual_vertices=nv,actual_triangles=ni//3,actual_used_vertices=len(native_used),source_used_vertices=len(used),
        native_to_expected=stats(actual),expected_to_native=stats(reverse),native_to_no_morph_negative=stats(nomorph),
        source_morph_vs_off_same_vertex=stats(np.linalg.norm(expected[used]-control[used],axis=1)),
        native_bounds_cm=[X.min(0).tolist(),X.max(0).tolist()],expected_bounds_cm=[E.min(0).tolist(),E.max(0).tolist()],
        # Explicit source geometric gate, not a pass conditional purely on UI.
        passed_surface_near=bool(actual.max()<=.3 and reverse.max()<=.3))
    out=native.with_suffix(native.suffix+'.proof.json')
    out.write_text(json.dumps(result,indent=2),encoding='utf8'); print(json.dumps(result,indent=2))
if __name__=='__main__':main()
