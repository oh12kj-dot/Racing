"""Follow a proven collision-free anatomical MCP flexion arc with the
coupled PIP/DIP pose held fixed. The prior diagnostic showed 30 degrees
more MCP flexion remained collision-free, contradicting the approximate
signed barrier's early stall. Use exact intersections rather than that
barrier, stop at first collision; no arbitrary parameter loop."""
from pathlib import Path
s=Path(__file__).with_name('solve_ring_coupled_contact.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('initial=exact(base)')])
prior=json.loads((t/'ring-distributed-flexion-feasibility.json').read_text());x0=np.array(prior['x_deg'])
start=time.monotonic();history=[];best=None;bestm=None;bestx=None
def evaluate(delta):
    x=x0.copy();x[0]+=delta
    Y=pose(x);m=exact(Y)
    row={'mcp_delta_deg':delta,'x_deg':x.tolist(),'exact':m}
    history.append(row);print(row,flush=True)
    return Y,m,x
def ok(m):return m['wheel_pairs']==0 and m['self_pairs']==0
def accept(m):return ok(m) and m['ring_pad']['rubber_gap_cm']<=.3 and (m['ring_pad']['pad_normal_toward_rubber_dot'] or 0)>0
last=0.;first=None
for delta in range(0,71,5):
    Y,m,x=evaluate(float(delta))
    if not ok(m):first=float(delta);break
    last=float(delta)
    if bestm is None or m['ring_pad']['rubber_gap_cm']<bestm['ring_pad']['rubber_gap_cm']:best,bestm,bestx=Y,m,x
    if accept(m):break
# If the first exact collision is encountered before a good contact, bound
# the last collision-free region to within 0.625 degrees (3 bisections).
if first is not None and not accept(bestm):
    for _ in range(3):
        d=(first+last)*.5;Y,m,x=evaluate(d)
        if ok(m):
            last=d
            if m['ring_pad']['rubber_gap_cm']<bestm['ring_pad']['rubber_gap_cm']:best,bestm,bestx=Y,m,x
            if accept(m):break
        else:first=d
out={'scope':'Exact constrained MCP arc using fixed coupled distal pose, original source/wrist and all other fingers. Discrete checkpoints, not proof of continuous motion between them. Not a whole hand.','last_tested_safe_delta_deg':last,'first_tested_collision_deg':first,'best_x_deg':bestx.tolist(),'best_exact':bestm,'ring_geometry_pass':accept(bestm),'history':history,'seconds':round(time.monotonic()-start,3)}
(t/'ring-exact-flexion-arc.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'ring-exact-flexion-arc.npz',vertices=best,initial_vertices=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('RESULT',json.dumps({k:v for k,v in out.items() if k!='history'}),flush=True)
