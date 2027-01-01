"""One linked little-finger solve, preserving the ring/index/thumb pass.
Measure its own distal radius and target direction, then exact full geometry
check along the coupled approach."""
from pathlib import Path
s=Path(__file__).with_name('solve_thumb_linked_patch_grip.py').read_text(encoding='utf-8-sig')
q=s[:s.index('assert np.max(np.linalg.norm(thumb_pose')]; before,sep,after=q.rpartition('    return skin(Rm,Tm)'); assert sep; exec(before+'    return Rm,Tm'+after)
thumbproof=json.loads((t/'thumb-linked-patch-grip.json').read_text());fixedrot,fixedtrans=thumb_pose(np.array(thumbproof['best_angles_deg']));fixed=skin(fixedrot,fixedtrans);assert np.max(np.linalg.norm(fixed-np.load(t/'thumb-linked-patch-grip.npz')['vertices'],axis=1))<.0001
lab='little';ids=[names.index(f'finger_0_{k}_R')for k in (1,2,3)];cs=[mapping[i][0] for i in ids];parent0=S@posed(B[cs[0]]['parent']);local=[np.linalg.inv(posed(B[n]['parent']))@posed(n) for n in cs];affected0=(weights*np.isin(j,ids)).sum(1)>1e-9
def digit(x):
    Rm=fixedrot.copy();Tm=fixedtrans.copy();parent=parent0.copy()
    for k,(i,n,m) in enumerate(zip(ids,cs,local)):
        parent=parent@m;e=[x[0],x[4],x[3]] if k==0 else [x[k],0.,0.]
        parent[:3,:3]=parent[:3,:3]@Rotation.from_euler('xyz',e,degrees=True).as_matrix()
        mat=parent@np.linalg.inv(rest(n));Rm[i]=C@mat[:3,:3]@C;Tm[i]=C@mat[:3,3]*100
    return skin(Rm,Tm)
assert np.max(np.linalg.norm(digit(np.zeros(5))-fixed,axis=1))<.0001
from scipy.optimize import brentq
pad=int(padids[lab]);root=fixedrot[ids[0]]@r[ids[0]]+fixedtrans[ids[0]]
p=fixed[pad];q,gap=nearest_surface(p,rubber);goal=q+unit(p-q)*.1;desired=float(np.linalg.norm(goal-root))
ring=json.loads((t/'ring-coupled-paddle-envelope.json').read_text());ratio=ring['best_x_deg'][2]/ring['best_x_deg'][1]
def radial(flex):
    return float(np.linalg.norm(digit(np.array([0.,flex,ratio*flex,0.,0.]))[pad]-root)-desired)
maxflex=min(67.9672419191201-3.3788334300439966,45./ratio)
if radial(0)*radial(maxflex)>0:flex=0. if abs(radial(0))<abs(radial(maxflex)) else maxflex
else:flex=float(brentq(radial,0.,maxflex))
x0=np.array([0.,flex,ratio*flex,0.,0.]);Y0=digit(x0);a=unit(Y0[pad]-root);b=unit(goal-root)
z=x0.copy();z[0]+=1.;aim=unit(digit(z)[pad]-root);assert (aim-a)@b>0
x0[0]=min(100.,float(np.degrees(np.arccos(np.clip(a@b,-1,1))))+8.)
def metric(Y):
    T=Y[f];pairs=wh.intersection_pairs(T);ps=[(i,k)for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size];pads=anatomical_pad_metrics(Y,f,rubber,padids)
    return {'wheel_pairs':len(pairs),'self_pairs':len(ps),'wheel_groups':dict(Counter(str(A['wheel_groups'][k])for i,k in pairs)),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in ps)),'pads':pads}
def ok(m):return m['wheel_pairs']==0 and m['self_pairs']==0 and all(m['pads'][k]['rubber_gap_cm']<=.3 and (m['pads'][k]['pad_normal_toward_rubber_dot'] or 0)>0 for k in ('ring','index','thumb'))
def accept(m):return ok(m) and m['pads'][lab]['rubber_gap_cm']<=.3 and (m['pads'][lab]['pad_normal_toward_rubber_dot'] or 0)>0
best=fixed;bm=metric(best);bx=np.zeros(5);history=[]
for k in range(1,21):
    x=x0*k/20;Y=digit(x);m=metric(Y);history.append({'fraction':k/20,'x_deg':x.tolist(),'exact':m})
    print('stage',k,'pad',m['pads'][lab],'wheel',m['wheel_groups'],'self',m['self_groups'],flush=True)
    if not ok(m):break
    if m['pads'][lab]['rubber_gap_cm']<bm['pads'][lab]['rubber_gap_cm']:best,bm,bx=Y,m,x
    if accept(m):break
out={'scope':'Little source distal radius plus MCP flexion; exact checkpoint path with ring/index/thumb retained. Not full grip.','target_distal_residual_cm':radial(flex),'target_x_deg':x0.tolist(),'best_x_deg':bx.tolist(),'best_exact':bm,'history':history,'little_geometry_pass':accept(bm)}
(t/'little-linked-radius-arc.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'little-linked-radius-arc.npz',vertices=best,initial_vertices=fixed,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('RESULT',json.dumps({k:v for k,v in out.items() if k!='history'}),flush=True)
