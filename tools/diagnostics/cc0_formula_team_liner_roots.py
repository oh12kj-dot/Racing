"""Source-only additional inner-liner whitelists, with unchanged common MCL pose.
Keep every directional exterior root; pin exact native twin counts and hash.
"""
from pathlib import Path
import json,sys,struct,numpy as np
from collections import Counter
p=Path('target/driver-redesign-20261229')
sys.path[:0]=[str(p/'formula-team-origin-design'),'tools/diagnostics']
from read_fto import read_fto
from road_v2_geometry import TriangleHash
q=p/'hand-posing-axis-corrected/real-grip-reference'
data=(p/'official-base-human-cc0/formula-raised-neutral-parametric-parts-closure-rail-terminal.fc0r').read_bytes()
off=12;parts=[]
for i in range(26):
 nn,nv,ni,h=struct.unpack_from('<IIIQ',data,off);off+=20;name=data[off:off+nn].decode();off+=nn;v=np.frombuffer(data,'<f8',nv*3,off).reshape(nv,3).copy();off+=24*nv;f=np.frombuffer(data,'<u4',ni,off).reshape(-1,3).copy();off+=4*ni;parts.append((name,v,f))
assert off==len(data)
liner=np.load(q/'team00-w39.50-z56.80-e5.0-k6.0-lower-liner-lining-envelope-paired-seat.npz')['rail_inner'][parts[1][2]]
for slot in map(int,sys.argv[1:]):
 stem=f'team{slot//2:02d}'; r=json.loads((q/(stem+'-operator-cavity-ancestry-w39.50-z56.80-e5.0-k6.0-screen.json')).read_text())
 assert not r['protected_roots'] and all(x['remaining_pairs']==0 for x in r['remaining'])
 x=read_fto(p/f'runtime-formula-team-origin-native/formula-team-origin-export.{slot:02d}.bin'); G=x['triangles'];parents=np.array([v[1] for v in x['faces']]);raw=x['raw'];rb=np.array([v for k,v in raw.values()])
 hx=TriangleHash(rb[:,:,[0,2,1]],3.);hz=TriangleHash(rb,4.)
 ix=np.flatnonzero(np.all(G.max(1)>=liner.min((0,1)),1)&np.all(G.min(1)<=liner.max((0,1)),1))
 pairs=TriangleHash(G[ix],3.).intersection_pairs(liner)
 candidates=set(r['removable_roots']); extras=set(map(int,parents[ix[pairs[:,1]]]))|{i for i,(k,t) in raw.items() if k==13}
 protected=[]
 for root in sorted(extras-candidates):
  k,t=raw[root];reason=k not in {10,11,13,20,21,30,31,34,35,46}
  if not reason and k not in (11,13):
   child=G[parents==root];pts=np.unique(np.round(np.concatenate([t,t.mean(0)[None],child.reshape(-1,3),child.mean(1)]),5),axis=0)
   for v in pts:
    hh=hx.vertical_hits(v[0],v[2]);hh=hh[hh*np.sign(v[1])>=0];outer=max(abs(hh),default=-1.);zz=hz.vertical_hits(v[0],v[1]);bottom=min(zz,default=1e9)
    if (outer>=0 and abs(v[1])>=outer-.05) or (bottom<1e8 and v[2]<=bottom+.05):reason=True;break
  if reason:protected.append(root)
  else:candidates.add(root)
 candidates=sorted(candidates);meta=[];candidate_set=set(candidates)
 for j in (slot,slot+1):
  m=x if j==slot else read_fto(p/f'runtime-formula-team-origin-native/formula-team-origin-export.{j:02d}.bin')
  h=0xcbf29ce484222325
  for root in candidates:
   k,t=m['raw'][root];assert k==raw[root][0] and np.array_equal(t,raw[root][1])
   for b in struct.pack('<IH9d',root,k,*t.ravel()): h=((h^b)*0x100000001b3)&0xffffffffffffffff
  meta.append({'slot':j,'total_raw':m['totalraw'],'total_final':m['totalfinal'],'removed_final_faces':sum(f[1] in candidate_set for f in m['faces']),'fnv':f'{h:016x}'})
 out={'candidate_roots':candidates,'protected':protected,'meta':meta}
 (q/(stem+'-preview-liner-overlap-roots.json')).write_text(json.dumps(out,indent=2))
 print(stem,'roots',len(candidates),'protected retained',len(protected),'meta',meta,flush=True)