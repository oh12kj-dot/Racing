"""Transfer the proven ring strategy to one neighboring digit (middle),
with ring pose retained. Solve linked distal radius from measured surface
distance, then advance along exact MCP flexion and avoid actual paddle
envelope when it is the blocker. No guessed old global joint positions."""
from pathlib import Path
s=Path(__file__).with_name('solve_ring_coupled_contact.py').read_text(encoding='utf-8-sig')
# preserve the verified ring solution as actual corrected bone transforms
exec(s[:s.index('assert np.max(np.linalg.norm(pose')].replace('return skin(Rm,Tm)','return Rm,Tm'))
from scipy.optimize import brentq
from anatomical_hand_grip_gate import anatomical_pad_metrics,nearest_surface
ring=json.loads((t/'ring-coupled-paddle-envelope.json').read_text())
ringrot,ringtrans=pose(np.array(ring['best_x_deg']))
ringmesh=skin(ringrot,ringtrans)
assert np.max(np.linalg.norm(ringmesh-np.load(t/'ring-coupled-paddle-envelope.npz')['vertices'],axis=1))<.0001
lab='middle';ids=[names.index(f'finger_2_{k}_R') for k in (1,2,3)];cs=[mapping[i][0] for i in ids];parent0=S@posed(B[cs[0]]['parent']);local=[np.linalg.inv(posed(B[n]['parent']))@posed(n) for n in cs];affected0=(weights*np.isin(j,ids)).sum(1)>1e-9
def digit(x):
    Rm=ringrot.copy();Tm=ringtrans.copy();parent=parent0.copy()
    for k,(i,n,m) in enumerate(zip(ids,cs,local)):
        parent=parent@m;e=[x[0],x[4],x[3]] if k==0 else [x[k],0.,0.]
        parent[:3,:3]=parent[:3,:3]@Rotation.from_euler('xyz',e,degrees=True).as_matrix()
        mat=parent@np.linalg.inv(rest(n));Rm[i]=C@mat[:3,:3]@C;Tm[i]=C@mat[:3,3]*100
    return skin(Rm,Tm)
assert np.max(np.linalg.norm(digit(np.zeros(5))-ringmesh,axis=1))<.0001
pad=int(padids[lab]);root=ringrot[ids[0]]@r[ids[0]]+ringtrans[ids[0]]
p=ringmesh[pad];q,gap=nearest_surface(p,rubber);goal=q+unit(p-q)*.1
desired=float(np.linalg.norm(goal-root))
# Proven ring PIP:DIP control ratio gives an anatomical flexion synergy;
# solve the amount using this digit's own measured lengths and pad radius.
ratio=ring['best_x_deg'][2]/ring['best_x_deg'][1]
def radial(flex):
    x=np.array([0.,flex,ratio*flex,0.,0.]);return float(np.linalg.norm(digit(x)[pad]-root)-desired)
maxflex=min(75.-18.056151597829206,45./ratio)
if radial(0)*radial(maxflex)>0:
    print('No exact radial solution under old observed PIP reference; use closest feasible endpoint once.')
    flex=0. if abs(radial(0))<abs(radial(maxflex)) else maxflex
else:flex=float(brentq(radial,0.,maxflex))
x0=np.array([0.,flex,ratio*flex,0.,0.])
print('middle radial target cm',desired,'distal flex PIP DIP',x0[1:3].tolist(),'radial residual',radial(flex),flush=True)
def exact_digit(Y):
    T=Y[f];pairs=wh.intersection_pairs(T);ps=[(i,k) for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size]
    pads=anatomical_pad_metrics(Y,f,rubber,padids)
    return {'wheel_pairs':len(pairs),'self_pairs':len(ps),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]])) for i,k in ps)),'wheel_groups':dict(Counter(str(A['wheel_groups'][k]) for i,k in pairs)),'middle_pad':pads[lab],'ring_pad':pads['ring']}
def ok(m):return m['wheel_pairs']==0 and m['self_pairs']==0 and m['ring_pad']['rubber_gap_cm']<=.3 and (m['ring_pad']['pad_normal_toward_rubber_dot'] or 0)>0
def accept(m):return ok(m) and m['middle_pad']['rubber_gap_cm']<=.3 and (m['middle_pad']['pad_normal_toward_rubber_dot'] or 0)>0
# Begin with verified ring and no new shape. Advance coupled distal+MCP
# curl along a fixed scale until a real obstruction or verified contact.
best=ringmesh;bestm=exact_digit(best);bestx=np.zeros(5);history=[]
# Determine geometric target MCP angle from radial-matched pad direction.
Y0=digit(x0);a=unit(Y0[pad]-root);b=unit(goal-root)
# Calculate the signed approach direction via positive MCP flex tangent.
z=x0.copy();z[0]+=1.;aim=unit(digit(z)[pad]-root)
desiredangle=float(np.degrees(np.arccos(np.clip(a@b,-1,1))))
assert (aim-a)@b>0,'positive MCP flex does not approach actual rubber'
mcpmax=min(90.,desiredangle+8.)
x0[0]=mcpmax
print('middle planned flex target',x0.tolist(),flush=True)
start=time.monotonic()
for k in range(1,21):
    x=x0*(k/20.);Y=digit(x);m=exact_digit(Y);history.append({'fraction':k/20.,'x_deg':x.tolist(),'exact':m});print(history[-1],flush=True)
    if not ok(m):break
    if m['middle_pad']['rubber_gap_cm']<bestm['middle_pad']['rubber_gap_cm']:best,bestm,bestx=Y,m,x
    if accept(m):break
out={'scope':'One linked middle-digit geometric approach, ring retained, fixed wrist and all other bone transforms. Exact sampled checkpoints only. No product acceptance.','radial_target_cm':desired,'distal_flex_solution_deg':flex,'radial_residual_cm':radial(flex),'mcp_target_deg':mcpmax,'best_exact':bestm,'best_x_deg':bestx.tolist(),'history':history,'seconds':round(time.monotonic()-start,3),'middle_geometry_pass':accept(bestm)}
(t/'middle-linked-radius-arc.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'middle-linked-radius-arc.npz',vertices=best,ring_fixed_vertices=ringmesh,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('RESULT',json.dumps({k:v for k,v in out.items() if k!='history'}),flush=True)
