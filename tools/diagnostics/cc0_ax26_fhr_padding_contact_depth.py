"""Read-only localization/depth of already captured AX26 yaw-vs-pad contacts.
No new poses, hardware changes, simulation or build. Local signed projection is not a compression law.
"""
from pathlib import Path
import time
start=time.perf_counter();p=Path('target/driver-redesign-20261229');s=Path('tools/diagnostics/cc0_ax26_actual_yaw_fhr_screen.py').read_text(encoding='utf8');exec(s[:s.index('result=[]; meshes={}')]);
Y=np.load(D/'cc0-ax26-raised-fhr-yoke-envelope-diagnostic.npz');saved=np.load(D/'cc0-ax26-fhr-adjustable-padding-screen-samples.npz');rows=[];mesh={}
# Determine each pad face's exterior by local center of the intact 13mm layer.
for label,theta,side in [('negative',float(yaw.min()),'L'),('positive',float(yaw.max()),'R')]:
 P,Q=pose(theta,0.,0.,0.);Vn=deform_skin(M,P);T=Vn[F];NV=deform_skin(NM,P);Nd=NV[NF];
 pad=saved['pad_original_'+side]; H=TriangleHash(pad,3.);lo=Y['yoke_lower_'+side];cent=lo[:,lo.shape[1]//2].copy();cent[:,2]+=.65
 def sign(tri):
  mid=tri.mean(0); q=np.array([np.interp(mid[0],cent[:,0],cent[:,i]) for i in range(3)]);n=np.cross(tri[1]-tri[0],tri[2]-tri[0]);return 1. if (n@(mid-q))>=0 else -1.
 for mode,G in [('clothed',T[affected]),('bare',Nd[nhead])]:
  pairs=H.intersection_pairs(G); depth=[];areas=[];faces=[]
  for i,j in pairs:
   a=G[i];b=pad[j];d0,area=measure(a,b,sign(b));depth.append(d0);areas.append(area);faces.append(a)
  depth=np.array(depth);areas=np.array(areas);worst=int(depth.argmax()) if len(depth) else -1
  # Local depth is the body surface under its intersecting pad facet, projected only inside overlap.
  # Also sample all affected surface vertices, exact vertical pad intervals to locate point-in-pad.
  vv=np.unique(G[pairs[:,0]].reshape(-1,3),axis=0) if len(pairs) else np.empty((0,3));inside=[]
  for v in vv:
   z=H.vertical_hits(v[0],v[1]);
   if len(z)>=2 and z[0]+1e-7<v[2]<z[-1]-1e-7:inside.append([v.tolist(),float(v[2]-z[0]),float(z[-1]-v[2])])
  r={'label':label,'side':side,'content':mode,'yaw_deg':theta,'pairs':len(pairs),'max_local_signed_depth_cm':float(depth.max()) if len(depth) else 0.,'projected_area_sum_cm2':float(areas.sum()),'body_hit_bounds_cm':[np.min(faces,axis=(0,1)).tolist(),np.max(faces,axis=(0,1)).tolist()] if faces else [],'worst_body_face_cm':G[pairs[worst,0]].tolist() if worst>=0 else [],'worst_pad_face_cm':pad[pairs[worst,1]].tolist() if worst>=0 else [],'sample_interior_vertices':len(inside),'max_vertical_into_pad_from_underside_cm':max([a[1] for a in inside],default=0.),'minimum_remaining_layer_vertical_cm':min([a[2] for a in inside],default=None)}
  if mode=='bare':
   mesh[label+'_bare']=G[pairs[:,0]];mesh[label+'_pad_hits']=pad[pairs[:,1]]
  else:mesh[label+'_clothed']=G[pairs[:,0]]
  rows.append(r);print(json.dumps(r),flush=True)
proof={'scope':'Previously evaluated recorded yaw endpoints and exact source pad; local signed face projection of crossing body surfaces, sampled point-in-pad depth vertical interval (not compression load or global elastic strain). No motion or new candidate tested. Original 13mm layer thickness vertical, not local normal material thickness.','rows':rows,'seconds':time.perf_counter()-start}
(D/'cc0-ax26-fhr-padding-contact-depth-proof.json').write_text(json.dumps(proof,indent=2),encoding='utf8');np.savez(D/'cc0-ax26-fhr-padding-contact-depth-samples.npz',**mesh)
