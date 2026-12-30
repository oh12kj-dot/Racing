"""Generate full native FL5 visual trim split from exact component lineage."""
from road_gr86_lower_package_root import *
from road_supra_z_toeboard_package import clip1,tri
import struct, hashlib
p=Path('target/driver-redesign-20261229'); b=p/'runtime-road-approx-full-trim-export/mesh'
def native(file):
 d=file.read_bytes(); n,ni=struct.unpack_from('<ii',d); v=np.frombuffer(d,'<f8',n*3,8).reshape(-1,3); ix=np.frombuffer(d,'<i4',ni,8+n*64).reshape(-1,3);return v[ix]
cur=native(b/'07_trim.bin'); _,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.07.bin')
g=parts[2]; expected=np.load(p/'civic-oem-front-cabin-fixed-edge-mesh.npz'); ident=json.loads((p/'civic-approx-full-native-trim-map-identity.json').read_text())
# Use the exact previously proved map functions (no top-level run or test).
src=(p/'civic_oem_front_cabin_fixed_edge.py').read_text(encoding='utf-8-sig')
sidehash=TriangleHash(merged(parts,(1,3))[:,:,[0,2,1]],5.);tophash=TriangleHash(merged(parts,(1,3)),5.);cache={}
exec(src[src.index('def dash'):src.index('# Preserve roof/rear mirror')])
spec=[('fascia_pad_details',204018,209850,dash),('lower_dash',209850,210038,lower),('passenger_lower',210038,210132,lower),('side_returns',210228,211628,dash),('instrument_hood_screen',211628,212144,lambda v:translate(v,35.5,12.6)),('screen_honeycomb_climate',212200,217396,dash),('console_boot_cups',217660,218844,console)]
mapped={}; differences={}
for name,a,z,fun in spec:
 v=fun(cur[a:z].copy())
 for i,j,perm in ident['mapping'][name]:
  if j<a or j>=z:continue
  k=i-ident['ranges'][name]['cropped'][0]
  delta=np.max(np.abs(v[j-a][perm]-expected[name][k]))
  differences[name]=max(differences.get(name,0),float(delta))
  assert delta<.0005,(name,i,j,delta)
  # Use one analytic mapping on all vertices, preserving shared positions.
 mapped.update({j:v[j-a] for j in range(a,z)})
print('exact cropped mapped maximum',differences,flush=True)
def flank(v):
 out=[]
 for t in v:
  for xl,xh in [(-100.,18.),(18.,28.),(28.,65.),(65.,74.),(74.,100.)]:
   a=clip1(clip1(t,0,xl,True),0,xh,False)
   if len(a)<3:continue
   for zl,zh in [(-100.,27.),(27.,40.),(40.,60.),(60.,64.),(64.,150.)]:
    q=clip1(clip1(a,2,zl,True),2,zh,False)
    if len(q)<3:continue
    q=q.copy();x=q[:,0];z=q[:,2];w=np.minimum(np.clip((x-18.)/10.,0,1),np.clip((74.-x)/9.,0,1))*np.minimum(np.clip((z-27.)/13.,0,1),np.clip((64.-z)/4.,0,1));q[:,1]-=w*np.maximum(0.,q[:,1]-10.7);out.extend(tri(q))
 return np.asarray(out)
assert ident['mapping']['console_boot_cups'][250][1]==217660
# Full original first 264 triangle loft including 14 triangles outside cropped RFIT.
toe_new=toe(cur[210132:210228].copy());flank_new=flank(console(cur[217396:217660].copy()))
extra={'Toe':toe_new,'Column':expected['column'],'Floor':expected['footwell_extension'],'Flank':flank_new}
for a,z in ((210132,210228),(212144,212200),(217396,217660)):
 for j in range(a,z): mapped[j]=None
# The complete native shell exposes a passenger edge absent from the cropped
# positive-Y driver proof. Apply same 2.2cm tuck to outboard non-RFIT vertices.
fullouter=np.concatenate([native(b/'07_paint.bin'),native(b/'07_glass.bin')])
qouter=fullouter[np.all(fullouter.max(1)>=[30,-100,55],axis=1)&np.all(fullouter.min(1)<=[110,-50,130],axis=1)]
sf=TriangleHash(qouter[:,:,[0,2,1]],5.);tf=TriangleHash(qouter,5.)
known={tuple(np.round(x,5))for name,rows in ident['mapping'].items() for _,j,_ in rows for x in cur[j]}
fix={}
for j,t in mapped.items():
 if t is None:continue
 for k,q in enumerate(t):
  if q[1]>=-60 or q[2]<70:continue
  key=tuple(np.round(cur[j,k],5))
  if key in known:continue
  if key not in fix:
   u=q.copy();h=-sf.vertical_hits(u[0],u[2]);h=h[h>50]
   if len(h):u[1]=-min(abs(u[1]),max(58.,float(min(h))-2.2))
   h=tf.vertical_hits(u[0],u[1]);h=h[h>70]
   if len(h):u[2]=min(u[2],float(min(h))-2.2)
   fix[key]=u
  t[k]=fix[key]
print('full passenger tuck verts',len(fix),flush=True)
def point(x): return 'FVector('+','.join(f'{q:.8f}' for q in x)+')'
def line(t):return '{'+','.join(point(x)for x in t)+'}'
def nondeg(t):return np.linalg.norm(np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0]),axis=1)>1e-8
# Native identity exact ordered triangle positions. Unmapped triangles unchanged.
out=['// Exact full-native FL5 trim face lineage; KJ-approved approximate visual-only cabin.',f'static constexpr int32 CivicApproxTrimExpectedSourceFaceCount={len(cur)};', 'static const FCivicApproxTrimFace CivicApproxTrimFaces[]={']
for j,new in sorted(mapped.items()):
 out.append('    {'+str(j)+','+line(cur[j])+','+('{},true' if new is None else line(new)+',false')+'},')
out.append('};')
for name,t in extra.items():
 t=t[nondeg(t)];extra[name]=t
 out.extend([f'static constexpr int32 CivicApprox{name}TriangleCount={len(t)};',f'static const FVector CivicApprox{name}Triangles[]={{'])
 out.extend('    '+point(q)+',' for q in t.reshape(-1,3));out.append('};')
file=p/'RoadCivicApproxTrimMapCandidate.inl';file.write_text('\n'.join(out)+'\n')
# New full geometry beyond crop still requires shell check; compare changed components.
outer=np.concatenate([native(b/'07_paint.bin'),native(b/'07_glass.bin')]); selected=np.array([x for x in mapped.values() if x is not None]);allnew=np.concatenate([selected,*extra.values()]);lo,hi=allnew.reshape(-1,3).min(0),allnew.reshape(-1,3).max(0);outer=outer[np.all(outer.max(1)>=lo,axis=1)&np.all(outer.min(1)<=hi,axis=1)]
pairs=TriangleHash(outer,5.).intersection_pairs(allnew)
report=dict(source_faces=len(cur),mapped_faces=len(mapped),replacement_faces=len(allnew),cropped_max_coordinate_difference=differences,extra_counts={k:len(v)for k,v in extra.items()},full_outer_pairs=len(pairs),outer_hit_bounds=[allnew[np.unique(pairs[:,0])].reshape(-1,3).min(0).tolist(),allnew[np.unique(pairs[:,0])].reshape(-1,3).max(0).tolist()]if len(pairs)else[],sha=hashlib.sha256(file.read_bytes()).hexdigest())
(p/'civic-approx-full-native-trim-map-proof.json').write_text(json.dumps(report,indent=2));print(report,flush=True)


