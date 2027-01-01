"""Source gear-only correction to frozen V22 adult. Same bones/anthropometry.
OEM racing boot guidance: ~1cm toe allowance over long toe in thin sock.
Our visual wall allowances 2mm fore+aft; actual factory wall CAD unavailable.
No uniform foot or body scale, heel/ankle and width unchanged.
"""
import numpy as np,json,hashlib
from pathlib import Path
p=Path('target/driver-redesign-20261229');src=p/'v22-single-adult-whole-neutral-diagnostic.npz';assert hashlib.sha256(src.read_bytes()).hexdigest()=='f960db4d31151947eab8c5b746fb7d62e3585598e17cc44655d8aa466231a9e5'
Z=np.load(src);out={k:Z[k].copy()for k in Z.files};V=out['vertices'];T=out['triangles'];mat=out['materials'];J=out['joints'];WT=out['weights'];nm=out['names'];allboot=np.unique(T[np.isin(mat,[4,5])]);names=nm[J];proof=[]
target=27.5+1.+.2+.2
for s in 'RL':
 mask=np.all((WT<1e-9)|(names=='foot_'+s),axis=1);ids=allboot[mask[allboot]];ci=list(nm).index('foot_'+s);old=V[ids].copy();lo,hi=old[:,0].min(),old[:,0].max();ext=target-(hi-lo);center=out['rest_positions'][ci]
 # Keep all heel/ankle/rear foot points, gradually advance only metatarsal
 # forepart to toe-box. Exact original 3D transverse shape and thickness.
 u=np.clip((old[:,0]-(center[0]+8.))/(hi-(center[0]+8.)),0.,1.);w=u*u*(3.-2.*u);dx=ext*w
 for k in ('vertices','neutral_A_vertices','standard_standing_vertices'):out[k][ids,0]+=dx
 long=np.array([22.4,0.,1.2]);long/=np.linalg.norm(long);out['source_seated_diagnostic_vertices'][ids]+=dx[:,None]*long
 new=out['vertices'][ids];proof.append(dict(side=s,source_outer_length_cm=float(hi-lo),new_outer_length_cm=float(np.ptp(new[:,0])),planned_inner_length_cm=28.5,estimated_wall_allowance_cm=[.2,.2],barefoot_median_cm=27.5,toe_room_cm=1.,original_width_cm=float(np.ptp(old[:,1])),new_width_cm=float(np.ptp(new[:,1])),estimated_inner_width_cm=float(np.ptp(new[:,1])-.4),barefoot_mean_width_cm=10.25366922234392,heel_max_delta_cm=float(abs(dx[old[:,0]<=(center[0]+8.)]).max()),max_forepart_extension_cm=float(dx.max()),vertex_count=len(ids)))
dst=p/'v22-single-adult-whole-neutral-bootfit.npz';np.savez_compressed(dst,**out);sha=hashlib.sha256(dst.read_bytes()).hexdigest();nonboot=np.setdiff1d(np.arange(len(V)),allboot);assert np.array_equal(Z['vertices'][nonboot],out['vertices'][nonboot]);assert np.array_equal(Z['rest_positions'],out['rest_positions'])
q=dict(prior_sha256=hashlib.sha256(src.read_bytes()).hexdigest(),new_sha256=sha,source='https://gb.alpinestars.com/blogs/blog-post/top-5-auto-racing-shoes-for-grip-flex-and-fire-safety',measured_cohort_mean_cm=27.490580503833513,details=proof,exact_nonboot_vertices_unchanged=True,all_joint_centers_axes_weights_topology_unchanged=True,limitation='Designed inner allowance, not measured factory interior or nude foot mesh. Exact pressure/heel/vehicle fit must be re-proven. Actual external sole+upper still same thickness and physical bonded construction.')
(p/'v22-single-adult-bootfit-proof.json').write_text(json.dumps(q,indent=2));print(q,flush=True)
