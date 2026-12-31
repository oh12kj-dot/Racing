"""FL5 exact native full trim component identity screen (no source edits)."""
from road_gr86_lower_package_root import *
from scipy.spatial import cKDTree
import struct,hashlib
p=Path('target/driver-redesign-20261229');src=p/'runtime-road-approx-full-trim-export/mesh/07_trim.bin';buf=src.read_bytes();n,ni=struct.unpack_from('<ii',buf);v=np.frombuffer(buf,'<f8',n*3,8).reshape(-1,3);idx=np.frombuffer(buf,'<i4',ni,8+n*64).reshape(-1,3);cur=v[idx];_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.07.bin');g=parts[2];meta=json.loads((p/'civic-oem-front-cabin-fixed-edge-prototype.json').read_text())['components'];tree=cKDTree(cur.mean(1));ranges={};mapping={}
for name,q in meta.items():
 s=q.get('source')
 if not s:continue
 a,b=s;old=g[a:b+1];near=tree.query_ball_point(old.mean(1),.001);rows=[];amb=[];gap=[]
 for i,(t,cand)in enumerate(zip(old,near),a):
  good=[]
  for j in cand:
   d=np.linalg.norm(t[:,None]-cur[j][None],axis=2);perm=d.argmin(1)
   if len(set(perm))==3 and d[np.arange(3),perm].max()<.0005:good.append((j,perm.tolist(),float(d[np.arange(3),perm].max())))
  if len(good)!=1:amb.append([i,len(good),[int(x[0])for x in good]]);continue
  j,perm,d=good[0];rows.append((i,j,perm));gap.append(d)
 ids=np.array([r[1]for r in rows]);ranges[name]=dict(cropped=[a,b],count=len(rows),full_min=int(ids.min()),full_max=int(ids.max()),full_range_size=int(ids.max()-ids.min()+1),gap_count=int(ids.max()-ids.min()+1-len(ids)),max_match=max(gap),ambiguous=amb)
 mapping[name]=rows;print(name,ranges[name],flush=True)
out=dict(full_faces=len(cur),full_vertices=n,sha=hashlib.sha256(buf).hexdigest(),ranges=ranges,mapping=mapping);(p/'civic-approx-full-native-trim-map-identity.json').write_text(json.dumps(out,indent=2))
