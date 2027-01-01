"""Exact transform-only paired FL5 pressure union for parallel seat design (unverified union)."""
from road_civic_approx_supported_mounted_endpoints import *
p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;pr=json.loads((p/'civic-approx-mounted-pedal-63-proof.json').read_text());u=json.loads((p/'civic-approx-coupled-ready-rest-proof.json').read_text());H=np.asarray(pr['H']);park=np.asarray(u['park']);ga=np.asarray(next(q['ankle']for q in pr['records']if q['pedal']==2 and q['u']==0));Q,act,_=parse_pose((p/'runtime-road-representative-final-gaps/cockpit.txt.skin-export-car-3-755').read_text(),r)
rows=[]
for q in pr['records']:
 k=q['pedal'];A=np.asarray(q['ankle']) if k==0 else park;C=np.asarray(q['ankle']) if k!=0 else ga;ps={}
 for s,T,pitch,ang in [('R',A,q['pitch'] if k==0 else 55.,0. if k==0 else -3.),('L',C,q['pitch'] if k!=0 else 55.,0.)]:
  a,b,c=[x+'_'+s for x in ('thigh','shin','foot')];h=H+r[a];pole=axis_rot(unit(T-h),ang)@(act[b][1]-act[a][1]);K,ka=chain(h,T,pole,43.5,43.);ps.update({a:(align(r[b]-r[a],K-h),h),b:(align(r[c]-r[b],T-K),K),c:(rot_y(-pitch),T)})
 rows.append(dict(label=f"pressure-{k}-{q['u']:.2f}",lower={n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y)in ps.items()}))
(p/'civic-approx-coupled-pressure-seat-input.json').write_text(json.dumps(dict(rows=rows,limitations='Transforms only, same final all-pressure run, no paired collision acceptance yet.'),indent=2))
print(len(rows))
