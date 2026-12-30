"""Assemble verified sparse pose corrections into ONE existing V9 adult.

No pose generation, nearest-vertex transfer, or unverified interpolation here.
Future final manifest must pin both signed Formula source proofs and selected
sourceSample indices; preserve V9 source geometry/rig/UV/weights and Crest 3.
A separate native gate must prove actual runtime control interpolation/LOD.
"""
from pathlib import Path
import argparse, hashlib, json, numpy as np
ROOT=Path('target/driver-redesign-20261229/official-base-human-cc0')
BASE_SHA='856df6ee0eb2f0a7e79d723caaf9f43c1b6aeef1deffc6641cf3c5b097618927'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def path_guard(s):
 p=(ROOT/s).resolve();assert p.is_relative_to(ROOT.resolve()),s;return p
def load(spec):
 p=path_guard(spec['file']);assert sha(p)==spec['sha256'],spec['file'];return np.load(p,allow_pickle=False)
def sparse(z,key,n):
 idx=z['indices'].astype(np.int64);q=z[key];assert idx.ndim==1 and len(idx)==len(np.unique(idx)) and (idx>=0).all()and(idx<n).all();assert q.shape[-2:]==(len(idx),3) and np.isfinite(q).all()
 d=np.zeros((*q.shape[:-2],n,3),np.float64);d[...,idx,:]=q;return d
def main():
 ap=argparse.ArgumentParser();ap.add_argument('manifest');ap.add_argument('output');a=ap.parse_args();mp=path_guard(a.manifest);out=path_guard(a.output);proof=out.with_suffix('.json');assert not out.exists() and not proof.exists()
 m=json.loads(mp.read_text(encoding='utf-8'));base_path=ROOT/'single-178-clothed-official-revised-v9.npz';assert m['base_sha256']==sha(base_path)==BASE_SHA
 z=np.load(base_path,allow_pickle=False);n=len(z['vertices']);assert n==19753 and len(z['names'])==50 and len(z['triangles'])==33444
 names=z['morph_names'].tolist();d=list(z['morph_positions']);assert names==['CrestHipSeated15','CrestBrakeDelta','CrestGasDelta']
 def add(name,q):
  assert name not in names and q.shape==(n,3) and np.isfinite(q).all() and np.count_nonzero(q),name;names.append(name);d.append(q)
 # All optional classes are explicitly pinned current V9 sources. Never use
 # placeholder candidates, missing sign, or partially failed path as final.
 formula=m.get('formula');road=m.get('road')
 if formula:
  assert formula['physical_gates_passed'] is True
  h=load(formula['hip']);assert str(h['source_asset_sha'])==BASE_SHA and int(h['source_vertex_count'])==n
  hip=sparse(h,'position_delta_cm',n);add('FormulaHipSeatedNeutral',hip)
  sign_data={}
  for label,spec in [('Left',formula['left']),('Right',formula['right'])]:
   assert spec['physical_gates_passed'] is True;A=load(spec);delta=sparse(A,'morph_positions',n);ang=np.asarray(A['angles_deg'],float)
   assert len(ang)==len(delta)and ang[0]==0. and np.all(np.diff(abs(ang))>0) and np.isfinite(ang).all() and (np.sign(ang[1:])==(-1 if label=='Left' else 1)).all()
   sel=spec['sample_indices'];assert len(sel)>=2 and sel[0]==0 and sel[-1]==len(ang)-1 and sel==sorted(set(sel))
   assert not np.any(np.linalg.norm(hip,axis=1)[None,:]*np.linalg.norm(delta,axis=2)>1e-12),'Formula lower and upper morph source overlap must be resolved explicitly'
   sign_data[label]=(ang,delta,sel)
  a0=sign_data['Left'][1][0];b0=sign_data['Right'][1][0]
  assert np.max(abs(a0-b0))<1e-9,'left/right neutral must be identical'
  add('FormulaUpperNeutral',a0)
  for label,(ang,delta,sel) in sign_data.items():
   for k in sel[1:]:
    # Names are angle indices with hundredths of degree; actual angle/time
    # identity is retained in manifest, no angle reinterpretation.
    add(f'FormulaUpper{label}{round(abs(ang[k])*100):04d}',delta[k]-a0)
 if road:
  for spec in road:
   assert spec['physical_gates_passed'] is True
   rr=load(spec);N=rr['morph_names'].tolist();A=rr['morph_positions'];assert N==spec['names'] and A.shape==(len(N),n,3)
   for name,q in zip(N,A):add(name,q)
 result={k:z[k]for k in z.files};result['morph_positions']=np.stack(d);result['morph_names']=np.asarray(names)
 for key in z.files:
  if key not in ('morph_names','morph_positions'):assert np.array_equal(result[key],z[key]),key
 assert np.array_equal(result['morph_positions'][:3],z['morph_positions'])
 np.savez_compressed(out,**result);proof.write_text(json.dumps(dict(base_sha256=BASE_SHA,manifest_sha256=sha(mp),output_sha256=sha(out),vertices=n,triangles=len(z['triangles']),bones=50,morph_names=names,affected_rows={name:int(np.count_nonzero(np.linalg.norm(q,axis=1)>1e-10))for name,q in zip(names,d)},all_non_morph_arrays_exact=True,crest_unchanged=True,active_weight_rule='Class-specific shapes only; unused class morphs zero; FormulaUpperNeutral=1 + only two adjacent signed key delta weights, FormulaHip independent. Road neutral plus validated held delta only when actual operator path separately proved.',limitation='Assembly only. Manifest must identify independently passed physical data; actual continuous runtime/LOD/whole-vehicle gates separate.'),indent=2));print(proof.read_text())
if __name__=='__main__':main()
