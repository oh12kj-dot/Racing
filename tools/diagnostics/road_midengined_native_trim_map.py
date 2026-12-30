"""Full native material-preserving trim fingerprints, exact RFIT lineage."""
from road_roof_seat_pose import *
from scipy.spatial import cKDTree
import struct,hashlib
p=Path('target/driver-redesign-20261229');base=p/'runtime-road-approx-full-trim-export/mesh'
def native(file):
 d=file.read_bytes();n,ni=struct.unpack_from('<ii',d);v=np.frombuffer(d,'<f8',n*3,8).reshape(-1,3);idx=np.frombuffer(d,'<i4',ni,8+n*64).reshape(-1,3);return v[idx]
fmt=lambda v:'FVector('+','.join(f'{float(x):.8f}'for x in v)+')'
line=lambda t:'{'+','.join(fmt(q)for q in t)+'}'
out=['// Full ordered native trim fingerprints. Matched to exact cropped RFIT proof.']
carpet=np.load(p/'midengined-carpet-recessed-terminal-candidates.npz');cols=np.load(p/'midengined-final-columns.npz');reports=[]
for fam,off,col in[(13,23718,31018),(14,23615,31223),(15,21317,32053)]:
 cur=native(base/f'{fam:02d}_trim.bin');id=json.loads((p/f'midengined-full-native-trim-identity-{fam}.json').read_text());a,b=id['mapping']['carpet_full_range'];cc=cur[a:b+1].copy();_,parts=load_export(p/f'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.{fam:02d}.bin');g=parts[2];v=cc.copy()
 # Exact mapped source vertices from previous driver-side proof; preserve
 # all duplicated vertices consistently across full native faces.
 old=g[off:off+160].reshape(-1,3).astype(float);new=carpet[str(fam)].reshape(-1,3).astype(float);tree=cKDTree(old)
 use=np.all(cur.max(1)>=[67.9,-90,19.],axis=1)&np.all(cur.min(1)<=[68.1,90,30.],axis=1);use[a:b+1]=False;uh=TriangleHash(cur[use],4.);flat=v.reshape(-1,3);dist,ix=tree.query(flat)
 for i,x in enumerate(flat):
  if dist[i]<.0005:
   # use previous exact displacement (retain full source precision)
   x+=new[ix[i]]-old[ix[i]]
  elif abs(x[0]-68.)<.0005:
   z=uh.vertical_hits(x[0],x[1]);z=z[(z>=20)&(z<=29.)]
   if len(z):x[2]=min(x[2],float(max(z))-.10)
 maps={a+i:q for i,q in enumerate(v)};deltas=[]
 for oldidx,j,perm,_ in id['mapping']['carpet']:
  d=np.max(abs(maps[j][perm]-carpet[str(fam)][oldidx-off]));deltas.append(float(d));assert d<.0005
 for oldidx,j,perm,_ in id['mapping']['column']:
  q=cur[j].copy();q[perm]=cols[str(fam)][oldidx-col];maps[j]=q
 changed=np.asarray([maps[j]for j in sorted(maps)]);ori=np.asarray([cur[j]for j in sorted(maps)]);outer=np.concatenate([native(base/f'{fam:02d}_paint.bin'),native(base/f'{fam:02d}_glass.bin')]);lo=np.minimum(changed.reshape(-1,3).min(0),ori.reshape(-1,3).min(0));hi=np.maximum(changed.reshape(-1,3).max(0),ori.reshape(-1,3).max(0));outer=outer[np.all(outer.max(1)>=lo,axis=1)&np.all(outer.min(1)<=hi,axis=1)];oh=TriangleHash(outer,5.);old_cross=len(oh.intersection_pairs(ori));new_cross=len(oh.intersection_pairs(changed));out.append(f'static constexpr int32 MidEngineTrim{fam}Expected={len(cur)};');out.append(f'static const FMidEngineTrimFace MidEngineTrim{fam}Faces[]={{')
 for j,new0 in sorted(maps.items()):out.append('    {'+str(j)+','+line(cur[j])+','+line(new0)+'},')
 out.append('};');r=dict(family=fam,source_faces=len(cur),full_carpet=[a,b],mapped_faces=len(maps),cropped_delta_max=max(deltas),old_full_outer=old_cross,new_full_outer=new_cross,source_hash=id['sha256']);reports.append(r);print(r,flush=True)
file=p/'RoadMidEngineApproxTrimMap.inl';file.write_text('\n'.join(out)+'\n',encoding='utf-8');(p/'midengined-full-native-trim-map-proof.json').write_text(json.dumps(dict(rows=reports,sha=hashlib.sha256(file.read_bytes()).hexdigest()),indent=2))
