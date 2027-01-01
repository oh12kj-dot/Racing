"""Couple MCP flexion and roll to the full measured paddle clearance envelope.
Earlier fixed-roll routing improved clearance but another distal face met
the same paddle as flexion increased. Use the whole paddle XY envelope,
not the original single witness. Exact full-wheel/self gate each checkpoint."""
from pathlib import Path
s=Path(__file__).with_name('solve_ring_coupled_contact.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('initial=exact(base)')])
from scipy.optimize import brentq
prior=json.loads((t/'ring-clutch-clearance-arc.json').read_text());x0=np.array(prior['best_x_deg'])
paddle=wheel[A['wheel_groups']=='rear_clutch_narrow'];pmin=paddle.min((0,1));pmax=paddle.max((0,1))
ring_faces=np.flatnonzero(af & (np.asarray(face_labels)=='ring'))
# Full triangle XY overlap with conservative measured paddle bounding box.
# Require a 0.5mm vertical separation for all overlapping ring faces.
def clear(x):
    Y=pose(x);T=Y[f[ring_faces]];mn=T.min(1);mx=T.max(1)
    relevant=np.all((mn[:,:2]<=pmax[:2]+.02)&(mx[:,:2]>=pmin[:2]-.02),axis=1)
    if not relevant.any():return 1.
    return float(mn[relevant,2].min()-pmax[2]-.05)
def pass0(m):return m['wheel_pairs']==0 and m['self_pairs']==0
def accepted(m):return pass0(m) and m['ring_pad']['rubber_gap_cm']<=.3 and (m['ring_pad']['pad_normal_toward_rubber_dot'] or 0)>0
best=pose(x0);bestm=exact(best);bestx=x0.copy();history=[];assert pass0(bestm)
for step in range(0,11):
    x=x0.copy();x[0]+=step*1.5
    c0=clear(x)
    if c0<0:
        a=x.copy();a[4]=lo[4]
        if clear(a)<0:
            history.append({'step':step,'block':'roll clearance exceeds bound'});break
        def eq(r):
            y=x.copy();y[4]=r;return clear(y)
        # Conservative bound is nonsmooth when a face enters/leaves XY.
        # Bisection with a verified feasible endpoint.
        a=float(lo[4]);b=float(x[4])
        for _ in range(10):
            mid=.5*(a+b)
            if eq(mid)>=0:a=mid
            else:b=mid
        x[4]=a
        if clear(x)<-1e-5:break
    Y=pose(x);m=exact(Y);row={'step':step,'angles_deg':x.tolist(),'projected_paddle_clearance_cm':clear(x),'exact':m};history.append(row);print(row,flush=True)
    if not pass0(m):break
    if m['ring_pad']['rubber_gap_cm']<bestm['ring_pad']['rubber_gap_cm']:best,bestm,bestx=Y,m,x
    if accepted(bestm):break
out={'scope':'Geometry-derived full-paddle clearance envelope with coupled flexion/roll and fixed distal pose. All source geometry and wrist/other digits unchanged. Static exact checkpoints, not a whole hand.','initial':exact(pose(x0)),'best_exact':bestm,'best_x_deg':bestx.tolist(),'history':history,'seconds':round(time.monotonic()-start,3),'ring_geometry_pass':accepted(bestm)}
(t/'ring-coupled-paddle-envelope.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'ring-coupled-paddle-envelope.npz',vertices=best,initial_vertices=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('RESULT',json.dumps({k:v for k,v in out.items() if k!='history'}),flush=True)
