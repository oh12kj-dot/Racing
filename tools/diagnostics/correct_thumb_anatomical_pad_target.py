"""Contact target correction on retained right hand, not a blind snap.
The earlier solver claimed contact from any nearby vertex although its actual
anatomical thumb pad was distant. Restore thumb joint local rest and aim the
known pad at the measured rubber surface using a single geometry-derived CMC
swing. No iterative fitting, no changes to dimensions/other fingers/wheel."""
from pathlib import Path
import sys
s=Path(__file__).with_name('analyze_thumb_joint_counterfactual.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('cases=')])
from scipy.spatial.transform import Rotation
# The source anatomical pad identity was established independently from the
# neutral connected source. The old steering-wheel target is NOT reused.
pad=int(json.loads((D/'cc0-connected-R-hand-actual-wheel-pad-targets.json').read_text())['thumb']['new_pad_vertex'])
assert abs(float(np.sum(weights[pad]*(j[pad]==thumb[-1])))-1)<1e-6
neutral=reconstruct(set(controls)); old=X[pad]; p=neutral[pad]; q,dist=nearest(p)
# Surface clearance of 1 mm, avoiding mathematical interpenetration.
goal=q+unit(p-q)*.1
parent=posed(B[controls[0]]['parent']); root_matrix=parent@loc0[0]
root=C@root_matrix[:3,3]*100
direction=unit(p-root);desired=unit(goal-root);cross=np.cross(direction,desired)
theta=float(np.arctan2(np.linalg.norm(cross),direction@desired))
swing=Rotation.from_rotvec(unit(cross)*theta).as_matrix()
# Apply the minimal rigid rotation around the anatomical root; preserve all
# distal local transforms, bone lengths and the complete skin weights.
rr=rot.copy(); tt=trans.copy();parent=root_matrix.copy()
parent[:3,:3]=C@swing@C@parent[:3,:3]
for k,(i,n) in enumerate(zip(thumb,controls)):
    if k:parent=parent@loc0[k]
    m=parent@np.linalg.inv(rest(n));rr[i]=C@m[:3,:3]@C;tt[i]=C@m[:3,3]*100
Y=np.einsum('nk,nki->ni',weights,np.einsum('nkij,nj->nki',rr[j],v)+tt[j])
before=measure(X); after=measure(Y)
gap=lambda p:nearest(p)[1]
other=(weights*np.isin(j,thumb)).sum(1)<1e-9
before_pad=gap(old);neutral_pad=gap(p);after_pad=gap(Y[pad])
hits=wh.intersection_pairs(Y[f]);wg=A['wheel_groups']
# Exact gates: source anatomy pad, every triangle on the full wheel and
# self-contact, no hand resizing; other fingers not claimed improved.
digits={}
for label,src in zip(labels,s_labels):
    ix=np.flatnonzero(np.char.startswith(dom,src+'_'))
    digits[label]=gap_of(Y,ix)
accepted=bool(after['self_pairs']==0 and after['wheel_pairs']==0 and after_pad<=.3 and max(digits.values())<=.3)
out={'scope':'Single geometric thumb CMC correction. Anatomical pad vertex, nearest actual rubber triangle, fixed distal neutral, fixed body and four fingers. Not a complete grasp unless independent gates pass.','pad_vertex':pad,'before_any_thumb_vertex_gap_cm':groups['thumb']['posed_lbs_min_grip_gap_cm'],'before_anatomical_pad_gap_cm':before_pad,'neutral_pad_gap_cm':neutral_pad,'after_anatomical_pad_gap_cm':after_pad,'target_cm':goal.tolist(),'swing_deg':float(np.degrees(theta)),'pad_radial_length_cm':float(np.linalg.norm(p-root)),'target_radial_length_cm':float(np.linalg.norm(goal-root)),'shape_before':before,'shape_after':after,'unchanged_non_thumb_max_cm':float(np.max(np.linalg.norm(Y[other]-X[other],axis=1))),'actual_wheel_crossing_groups':{str(k):int(sum(wg[hits[:,1]]==k)) for k in np.unique(wg[hits[:,1]])},'digit_min_rubber_gaps_cm':digits,'accepted':accepted,'seconds':round(time.monotonic()-start,3)}
(t/'anatomical-thumb-pad-correction.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'anatomical-thumb-pad-correction.npz',vertices=Y,triangles=f,wheel=wheel,wheel_groups=wg,original_vertices=X,neutral_thumb_vertices=neutral,pad_vertex=pad)
print(json.dumps(out,indent=1))
