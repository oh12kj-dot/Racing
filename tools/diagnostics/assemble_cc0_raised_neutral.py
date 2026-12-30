"""Export a *single frozen raised Formula diagnostic* via exact inverse LBS.

Same V9 body, skeleton, texture coordinates, geometry and prior source morphs.
Only actual source apparel correction can add one raised neutral target; no
inferred pose, gear morph, arbitrary scale, interpolator or product claim.
The manifest must pin the independently checked exact physical endpoint.
"""
from pathlib import Path
import argparse,hashlib,json, numpy as np
ROOT=Path('target/driver-redesign-20261229/official-base-human-cc0')
BASE_SHA='856df6ee0eb2f0a7e79d723caaf9f43c1b6aeef1deffc6641cf3c5b097618927'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def guard(s):
 p=(ROOT/s).resolve();assert p.is_relative_to(ROOT.resolve());return p
def pinned(spec):
 p=guard(spec['file']);assert sha(p)==spec['sha256'];return p
def main():
 a=argparse.ArgumentParser();a.add_argument('manifest');a.add_argument('output');a.add_argument('--visual-preview',action='store_true');a=a.parse_args();mp=guard(a.manifest);out=guard(a.output);proof=out.with_suffix('.json');assert 'diagnostic' in out.stem.lower() and not out.exists() and not proof.exists()
 m=json.loads(mp.read_text(encoding='utf-8'));assert m['diagnostic_frozen_only'] is True and m['continuous_motion_passed'] is False
 bp=ROOT/'single-178-clothed-official-revised-v9.npz';assert sha(bp)==m['base_sha256']==BASE_SHA
 z=np.load(bp,allow_pickle=False);N=z['names'].tolist();V=z['vertices'];R=z['rest_positions'];J=z['joints'];W=z['weights'];F=z['triangles'];mat=z['materials'];assert len(N)==50 and len(V)==19753 and len(F)==33444
 pp=pinned(m['pose']);tp=pinned(m['target']);physical=pinned(m['physical_proof']);physical_data=json.loads(physical.read_text(encoding='utf-8'));assert physical_data['source_target_sha256']==sha(tp) and physical_data['source_pose_sha256']==sha(pp)
 # A separate explicit visual investigation is allowed only for the requested
 # frozen head/wrist appearance, never to satisfy the physical/product gate.
 if a.visual_preview:
  assert m.get('diagnostic_visual_preview_only') is True and physical_data.get('diagnostic_exact_endpoint_passed') is False and physical_data.get('visible_pose_eligible') is True and physical_data.get('unresolved_physical_gates')
 else:assert m.get('diagnostic_visual_preview_only',False) is False and physical_data['diagnostic_exact_endpoint_passed'] is True
 D0=json.loads(pp.read_text(encoding='utf-8'));pose=D0['pose'];assert set(pose)==set(N)
 D=np.asarray([pose[n]['rotation_from_reference']for n in N],float);Q=np.asarray([pose[n]['position_cm']for n in N],float);assert D.shape==(50,3,3)and Q.shape==(50,3)and np.isfinite(D).all()and np.isfinite(Q).all()
 assert np.max(abs(D@D.transpose(0,2,1)-np.eye(3)))<1e-6 and np.max(abs(np.linalg.det(D)-1))<1e-6
 X=np.load(tp,allow_pickle=False);T=X[m['target']['positions_key']];assert T.shape==V.shape and np.isfinite(T).all()
 def skin(v):return ((np.einsum('nkij,nkj->nki',D[J],v[:,None,:]-R[J])+Q[J])*W[:,:,None]).sum(1)
 raw=skin(V);offset=T-raw;rows=np.flatnonzero(np.linalg.norm(offset,axis=1)>1e-8);gear=np.unique(F[np.isin(mat,[2,3,4,5,6,7])]);assert len(rows)>0 and not np.isin(rows,gear).any(),'Only suit apparel may be morphed; gear moves through bones'
 op=np.einsum('nk,nkij->nij',W[rows],D[J[rows]]);sv=np.linalg.svd(op,compute_uv=False);assert sv[:,-1].min()>.03,'Degenerate LBS; no forced inverse'
 morph=np.zeros_like(V);morph[rows]=np.linalg.solve(op,offset[rows,:,None])[...,0];err=float(np.max(abs(skin(V+morph)-T)));assert err<1e-7
 result={k:z[k]for k in z.files};result['morph_names']=np.r_[z['morph_names'],['FormulaRaisedNeutral']];result['morph_positions']=np.concatenate([z['morph_positions'],morph[None]]);assert all(np.array_equal(result[k],z[k])for k in z.files if k not in ('morph_names','morph_positions'));assert np.array_equal(result['morph_positions'][:3],z['morph_positions'])
 np.savez_compressed(out,**result);proof.write_text(json.dumps(dict(source_sha256=BASE_SHA,manifest_sha256=sha(mp),pose_sha256=sha(pp),source_target_sha256=sha(tp),physical_proof_sha256=sha(physical),output_sha256=sha(out),morph_names=result['morph_names'].tolist(),new_apparel_rows=len(rows),max_reconstruction_error_cm=err,condition_max=float((sv[:,0]/sv[:,-1]).max()),all_other_geometry_rig_uv_equipment_exact=True,diagnostic_frozen_only=True,diagnostic_visual_preview_only=a.visual_preview,physical_endpoint_passed=not a.visual_preview,unresolved_physical_gates=physical_data.get('unresolved_physical_gates',[]),continuous_motion_passed=False,limitation='Exact frozen endpoint only; actual native skin, vehicle geometry, motion and production remain separate.'),indent=2),encoding='utf8');print(proof.read_text())
if __name__=='__main__':main()
