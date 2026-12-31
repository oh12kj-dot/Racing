"""Read saved regrasp/seat-track failure poses and classify exact residuals.
No optimization or repeated race/test."""
from gt3_v20_regrasp_seat_track import *
from collections import Counter
rows=[]
for name in ('revuelto','cayman'):
 q=json.loads((p/f'v20-regrasp-{name}-seattrack-proof.json').read_text());c=q['active_contact_refinement']['candidate'];P=dec(c['pose']);_,geo,meta=pose_source(name);v=deform_skin(M,P);U=deform_skin(m,P);dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];retain=np.isin(m.materials,[3,4,5,6,7])|((m.materials==2)&np.all(np.isin(dom[m.triangles],['head','neck']),axis=1));T=U[m.triangles[retain]];ids=np.flatnonzero(retain)
 G=TriangleHash(geo['trim'],5.);a=G.intersection_pairs(T);b=G.intersection_pairs(v[I]);ac=Counter(str(k) for k in dom[m.triangles[ids[np.unique(a[:,0])]]].ravel())if len(a)else {};bc=Counter(str(k)for k in tag[np.unique(b[:,0])])if len(b)else {}
 r0=dict(name=name,depth={s:c['self_depth'][s]['max_depth_cm']for s in 'RL'},Hdx=c['H_shift_cm'],recline=c['seat_recline_delta_deg'],retained_trim_pairs=len(a),retained_trim_dominant=ac,garment_trim_pairs=len(b),garment_regions=bc,retained_trim_AABB=[T[np.unique(a[:,0])].min((0,1)).tolist(),T[np.unique(a[:,0])].max((0,1)).tolist()]if len(a)else [],garment_trim_AABB=[v[I[np.unique(b[:,0])]].min((0,1)).tolist(),v[I[np.unique(b[:,0])]].max((0,1)).tolist()]if len(b)else [],contact_slack=q['active_contact_refinement']['optimizer']['slack'])
 rows.append(r0);print(r0,flush=True)
(p/'v20-regrasp-seattrack-failure-classification.json').write_text(json.dumps(rows,indent=2))
