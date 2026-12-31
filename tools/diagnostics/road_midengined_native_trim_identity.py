"""Full native source identity for approved mid-engine visual-only trim."""
from road_roof_seat_pose import *
from scipy.spatial import cKDTree
import struct,hashlib
p=Path('target/driver-redesign-20261229');base=p/'runtime-road-approx-full-trim-export/mesh'
def native(file):
 d=file.read_bytes();n,ni=struct.unpack_from('<ii',d);v=np.frombuffer(d,'<f8',n*3,8).reshape(-1,3);idx=np.frombuffer(d,'<i4',ni,8+n*64).reshape(-1,3);return v[idx],hashlib.sha256(d).hexdigest()
for fam,off,col in [(13,23718,31018),(14,23615,31223),(15,21317,32053)]:
 cur,sha=native(base/f'{fam:02d}_trim.bin');_,parts=load_export(p/f'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.{fam:02d}.bin');g=parts[2];tree=cKDTree(cur.mean(1));maps={}
 for name,a,n in [('carpet',off,160),('column',col,72)]:
  old=g[a:a+n];near=tree.query_ball_point(old.mean(1),.001);rows=[]
  for i,(t,cand) in enumerate(zip(old,near),a):
   good=[]
   for j in cand:
    d=np.linalg.norm(t[:,None]-cur[j][None],axis=2);perm=d.argmin(1)
    if len(set(perm))==3 and d[np.arange(3),perm].max()<.0005:good.append((int(j),perm.tolist(),float(d[np.arange(3),perm].max())))
   assert len(good)==1,(fam,name,i,len(good));j,perm,err=good[0];rows.append((i,j,perm,err))
  ids=np.array([r[1]for r in rows]);print(fam,name,'full',len(cur),'range',ids.min(),ids.max(),'span',ids.max()-ids.min()+1,'mapped',len(ids),'error',max(x[3]for x in rows),flush=True);maps[name]=rows
  # Locate full original primitive using exact source x ring stations.
  if name=='carpet':
   assert ids.max()-ids.min()+1==240; q=cur[ids.min():ids.max()+1]; assert np.all(np.min(abs(q[:,:,0,None]-np.array([-92.,-66.,-12.,29.,68.])),axis=2)<.0005); matching=[np.arange(ids.min(),ids.max()+1)]
   maps['carpet_full_range']=[int(matching[0][0]),int(matching[0][-1])]
 (p/f'midengined-full-native-trim-identity-{fam}.json').write_text(json.dumps(dict(full_count=len(cur),sha256=sha,mapping=maps),indent=2))

