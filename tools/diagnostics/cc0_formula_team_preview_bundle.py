"""Build verified per-team private preview bundles from existing source/liner results.
No UE assets changed. Identical poses/linings are reused by content hash.
Usage: <slot> <source basename> <liner basename> triples.
"""
from pathlib import Path
import sys,struct,json,numpy as np,hashlib,functools,collections
p=Path('target/driver-redesign-20261229');q=p/'hand-posing-axis-corrected/real-grip-reference'
sys.path[:0]=[str(p/'formula-team-origin-design'),'tools/diagnostics']
from read_fto import read_fto
from road_v2_geometry import TriangleHash
from ast import parse
fnv=lambda a:functools.reduce(lambda h,b:((h^b)*0x100000001b3)&0xffffffffffffffff,a,0xcbf29ce484222325)
# Reuse exact verified pose assembly code. No re-run of penetration tests here.
ss=Path('tools/diagnostics/cc0_formula_team_rb_cavity_screen.py').read_text(encoding='utf8');prefix=ss[:ss.index('for deg in (-33,0,33):')]
rawargs=sys.argv[1:];assert len(rawargs)%3==0
data=(p/'official-base-human-cc0/formula-raised-neutral-parametric-parts-closure-rail-terminal.fc0r').read_bytes()
off=12;parts=[]
for i in range(26):
 nn,nv,ni,h=struct.unpack_from('<IIIQ',data,off);off+=20;name=data[off:off+nn].decode();off+=nn;v=np.frombuffer(data,'<f8',nv*3,off).reshape(nv,3).copy();off+=24*nv;f=np.frombuffer(data,'<u4',ni,off).reshape(-1,3).copy();off+=4*ni;parts.append((name,v,f))
assert off==len(data)
manifest=[]
for i in range(0,len(rawargs),3):
 slot=int(rawargs[i]);src=q/rawargs[i+1];lin=q/rawargs[i+2];r=json.loads(src.read_text());m=json.loads(lin.read_text())
 assert not r['protected_roots'] and all(w['remaining_pairs']==0 for w in r['remaining'])
 assert m['outer_limit_violations']==0 and all(z['parts']['rail_inner']['body']==z['parts']['rail_inner']['wheel']==z['parts']['seat_shell']['body']==z['parts']['seat_shell']['wheel']==0 for z in m['results'])
 sys.argv=[sys.argv[0],'--slot',str(slot),'--wheel-x',str(r['wheel_x']),'--wheel-z',str(r['wheel_z']),'--elbow',str(r['elbow_pole_deg']),'--knee',str(r['knee_inward_deg']),'--foot-x',str(r.get('foot_x',0)),'--foot-z',str(r.get('foot_z',0))]
 env={};exec(compile(prefix,'cavity_common','exec'),env)
 doc=json.loads((q/'approved-grip-native-replay-paddle.json').read_text());samples={}
 for deg in range(-33,34,3):
  pose,qr,arms=env['team_pose'](deg)
  samples['rb-neutral' if deg==0 else f'rb-{deg:+03d}']={'degrees':deg,'pose':{n:dict(rotation_from_reference=np.round(a,9).tolist(),position_cm=np.round(b,9).tolist()) for n,(a,b) in pose.items()}}
 doc['samples']=samples;doc['source_pose_sha256']=hashlib.sha256(json.dumps(samples,sort_keys=True,separators=(',',':')).encode()).hexdigest();payload=json.dumps(doc,separators=(',',':')).encode('utf8');assert len(payload)<512*1024
 prefixname='team%02d'% (slot//2);(q/(prefixname+'-extended-pose.json')).write_bytes(payload)
 z=np.load(lin.with_suffix('.npz'));vmap={1:z['rail_inner'],7:z['seat_foam'],8:z['seat_shell']}
 fcl=bytearray(struct.pack('<II',0x314c4252,len(vmap)))
 for j,v in vmap.items():fcl+=struct.pack('<II',j,len(v))+np.asarray(v,dtype='<f8').tobytes()
 (q/(prefixname+'-extended-lining.fcl')).write_bytes(fcl)
 # Source lineage mask, protects directional exterior and retains original native source identity.
 x=env['x'];G=x['triangles'];parents=env['parents'];raw=x['raw'];hx=env['hx'];hz=env['hz'];liner=vmap[1][parts[1][2]]
 ix=np.flatnonzero(np.all(G.max(1)>=liner.min((0,1)),1)&np.all(G.min(1)<=liner.max((0,1)),1));pairs=TriangleHash(G[ix],3.).intersection_pairs(liner)
 candidates=set(r['removable_roots']);extra=set(map(int,parents[ix[pairs[:,1]]]))|{j for j,(k,t) in raw.items() if k==13};protected=[]
 for root in sorted(extra-candidates):
  k,t=raw[root];reason=k not in {10,11,13,20,21,30,31,34,35,46}
  if not reason and k not in (11,13):
   child=G[parents==root];pts=np.unique(np.round(np.concatenate([t,t.mean(0)[None],child.reshape(-1,3),child.mean(1)]),5),axis=0)
   for v in pts:
    hh=hx.vertical_hits(v[0],v[2]);hh=hh[hh*np.sign(v[1])>=0];outer=max(abs(hh),default=-1.);zz=hz.vertical_hits(v[0],v[1]);bottom=min(zz,default=1e9)
    if (outer>=0 and abs(v[1])>=outer-.05) or (bottom<1e8 and v[2]<=bottom+.05):reason=True;break
  if reason:protected.append(root)
  else:candidates.add(root)
 roots=sorted(candidates);rootset=set(roots);meta=[]
 for j in (slot,slot+1):
  t=x if j==slot else read_fto(p/f'runtime-formula-team-origin-native/formula-team-origin-export.{j:02d}.bin');raw_=[]
  for root in roots:
   k,v=t['raw'][root];assert k==raw[root][0] and np.array_equal(v,raw[root][1]);raw_.append(struct.pack('<IH9d',root,k,*v.ravel()))
  meta.append({'slot':j,'total_raw':t['totalraw'],'total_final':t['totalfinal'],'removed':sum(v[1] in rootset for v in t['faces']),'hash':f'{fnv(b"".join(raw_)):016x}'})
 rr=struct.pack('<II',0x31524346,len(roots))+np.asarray(roots,dtype='<u4').tobytes();(q/(prefixname+'-extended-roots.fcr')).write_bytes(rr)
 result={'stem':prefixname,'source':src.name,'liner':lin.name,'pose_fnv':f'{fnv(payload):016x}','pose_sha':doc['source_pose_sha256'],'lining_fnv':f'{fnv(fcl):016x}','root_fnv':f'{fnv(rr):016x}','root_count':len(roots),'preserved_outer_roots':len(protected),'wheel':[r['wheel_x'],0,r['wheel_z']],'foot':[r.get('foot_x',0),0,r.get('foot_z',0)],'knees':[samples['rb-neutral']['pose'][n]['position_cm'] for n in ('shin_R','shin_L')],'meta':meta}
 (q/(prefixname+'-extended-manifest.json')).write_text(json.dumps(result,indent=2));manifest.append(result);print(prefixname,'roots',len(roots),'protected',len(protected),'hashes',result['pose_fnv'],result['lining_fnv'],result['root_fnv'],flush=True)
# Regenerate only accepted data. Metadata preserved as separate file for review.