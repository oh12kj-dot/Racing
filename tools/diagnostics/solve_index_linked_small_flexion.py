"""After middle's upper route meets the still-open index, solve index
first while preserving the passed ring. Use linked flexion ratios from ring
and exact source index pad target rather than copied global directions."""
from pathlib import Path
s=Path(__file__).with_name('solve_middle_linked_radius_arc.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('pad=int(padids')].replace("lab='middle';ids=[names.index(f'finger_2_{k}_R')","lab='index';ids=[names.index(f'finger_3_{k}_R')"))
from scipy.optimize import brentq
pad=int(padids[lab]);rx=np.array(ring['best_x_deg'])
direction=np.array([1.,rx[1]/rx[0],rx[2]/rx[0],0.,0.])
def gap(t0):return nearest_surface(digit(direction*t0)[pad],rubber)[1]
# A measured positive one-degree sensitivity showed the pad approaches
# smoothly. Solve a 2.5mm target (3mm existing gate) without forcing contact.
assert gap(0)>.25 and gap(2.5)<.25
theta=float(brentq(lambda a:gap(a)-.25,0.,2.5,xtol=.001))
x=direction*theta;Y=digit(x)
T=Y[f];pairs=wh.intersection_pairs(T);sp=[(i,k) for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size]
pads=anatomical_pad_metrics(Y,f,rubber,padids)
passed=bool(len(pairs)==0 and len(sp)==0 and all(pads[k]['rubber_gap_cm']<=.3 and (pads[k]['pad_normal_toward_rubber_dot'] or 0)>0 for k in ('ring','index')))
out={'scope':'Fixed ring and wrist; linked index flex with previous measured exact pad target. Static, not whole hand.','initial_index_gap_cm':gap(0),'angles_deg':x.tolist(),'wheel_pairs':len(pairs),'self_pairs':len(sp),'wheel_groups':dict(Counter(str(A['wheel_groups'][k])for i,k in pairs)),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in sp)),'pads':pads,'index_geometry_pass':passed}
(t/'index-linked-small-flexion.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'index-linked-small-flexion.npz',vertices=Y,initial_vertices=ringmesh,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print(json.dumps(out),flush=True)
