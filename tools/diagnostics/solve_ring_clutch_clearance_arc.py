"""Follow a geometry-derived roll clearance around the measured clutch
paddle, then one exact MCP arc with the previously coupled distal angles.
The prior arc hit only distal-ring triangles at the paddle's top edge.
Do not shift/resize paddle, hand or wrist; stop at first exact obstacle."""
from pathlib import Path
s=Path(__file__).with_name('solve_ring_coupled_contact.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('initial=exact(base)')])
from scipy.optimize import brentq
proof=json.loads((t/'ring-exact-flexion-arc.json').read_text())
fail=next(row for row in proof['history'] if row['mcp_delta_deg']==proof['first_tested_collision_deg'])
xf=np.array(fail['x_deg']);Y0=pose(xf);pairs=wh.intersection_pairs(Y0[f]);assert len(pairs) and set(A['wheel_groups'][pairs[:,1]])=={'rear_clutch_narrow'}
wverts=np.unique(f[pairs[:,0]])
# Actual paddle top and witness skin patch, add 0.5mm projected clearance.
target=float(wheel[A['wheel_groups']=='rear_clutch_narrow'].max((0,1))[2]+.05)
def clear(roll):
    x=xf.copy();x[4]=roll;return float(pose(x)[wverts,2].min()-target)
assert clear(xf[4])<0 and clear(lo[4])>0
roll=float(brentq(clear,lo[4],xf[4],xtol=.02))
xp=np.array(proof['best_x_deg']);xp[4]=roll
history=[];best=None;bestm=None;bestx=None
def check(delta):
    x=xp.copy();x[0]+=delta;Y=pose(x);m=exact(Y);history.append({'delta_deg':delta,'x_deg':x.tolist(),'exact':m});print(history[-1],flush=True);return Y,m,x
def ok(m):return m['wheel_pairs']==0 and m['self_pairs']==0
def accept(m):return ok(m) and m['ring_pad']['rubber_gap_cm']<=.3 and (m['ring_pad']['pad_normal_toward_rubber_dot'] or 0)>0
last=None;first=None
for delta in range(0,36,3):
    Y,m,x=check(float(delta))
    if not ok(m):first=float(delta);break
    last=float(delta)
    if bestm is None or m['ring_pad']['rubber_gap_cm']<bestm['ring_pad']['rubber_gap_cm']:best,bestm,bestx=Y,m,x
    if accept(m):break
if bestm is not None and first is not None and not accept(bestm):
    for _ in range(3):
        d=(last+first)*.5;Y,m,x=check(d)
        if ok(m):
            last=d
            if m['ring_pad']['rubber_gap_cm']<bestm['ring_pad']['rubber_gap_cm']:best,bestm,bestx=Y,m,x
            if accept(m):break
        else:first=d
out={'scope':'Geometry-derived witness clearance over actual clutch paddle, exact static full wheel/self checkpoints. Fixed wrist, hand size, all geometry, and other fingers. Not full hand acceptance.','old_roll_deg':float(xf[4]),'new_roll_deg':roll,'paddle_top_plus_margin_cm':target,'initial_witness_min_z_cm':float(Y0[wverts,2].min()),'best_exact':bestm,'best_x_deg':bestx.tolist() if bestx is not None else None,'last_safe_delta_deg':last,'first_collision_delta_deg':first,'history':history,'seconds':round(time.monotonic()-start,3),'ring_geometry_pass':bool(bestm is not None and accept(bestm))}
(t/'ring-clutch-clearance-arc.json').write_text(json.dumps(out,indent=2),encoding='utf8')
if best is not None:np.savez_compressed(t/'ring-clutch-clearance-arc.npz',vertices=best,initial_vertices=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('RESULT',json.dumps({k:v for k,v in out.items() if k!='history'}),flush=True)
