"""Rebase the thumb and palm together on the actual F1 wheel. A bounded
diagnostic: retain existing ring/index contact, no scale or geometry changes.
Optimisation uses signed-surface screening; exact mesh checks decide acceptance."""
from pathlib import Path
s=Path(__file__).with_name('check_thumb_upper_button_reach.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('out={}')])
from scipy.optimize import least_squares
from scipy.spatial import cKDTree
s=Path(__file__).with_name('solve_ring_coupled_contact.py').read_text(encoding='utf-8-sig')
exec(s[s.index('class SignedSurface:'):s.index('ws=SignedSurface(wheel)')])
from anatomical_hand_grip_gate import anatomical_pad_metrics
import time
start=time.monotonic()
wheel_s=SignedSurface(wheel)
thumbmask=(weights*np.isin(j,thumbids)).sum(1)>1e-9
thumbface=np.any(thumbmask[f],axis=1)
staticface=~thumbface
soft=SignedSurface(V0[f[staticface]])
sample=np.flatnonzero(thumbmask)
# Whole shell including palms, with all face centroids as additional screening.
basepts=np.concatenate([V0,V0[f].mean(1)])
floor=np.minimum(.015,wheel_s.distance(basepts,k=12)-.005)
self_floor=np.minimum(.015,soft.distance(V0[sample],k=12)-.005)
rest_goal=np.array(json.loads((t/'thumb-inner-rest-and-button-path.json').read_text())['rest_target_cm'])
targets={}
for lab in ('ring','index'):
    k=padids[lab];q,g=nearest_surface(V0[k],rubber)
    targets[lab]=q+unit(V0[k]-q)*.15
center=np.asarray(W)
def fit(x):
    y=thumb_pose(x[6:])
    R=Rotation.from_rotvec(np.deg2rad(x[3:6])).as_matrix()
    return (y-center)@R.T+center+x[:3],y
def res(x,target):
    Y,y=fit(x)
    T=Y[f];pts=np.concatenate([Y,T.mean(1)])
    wn=wheel_s.distance(pts,k=12)
    sn=soft.distance(y[sample],k=12)
    out=[(Y[pad]-target)*8,(normal(Y)-np.array([1.,0.,0.]))*1.2]
    for name,q in targets.items():out.append((Y[padids[name]]-q)*5)
    # Preserve the already validated wrist as a prior, not a hard lock.
    out.extend([x[:3]*.4,x[3:6]*.045,(x[6:]-x0)*.018,
                np.maximum(floor-wn,0)*10,np.maximum(self_floor-sn,0)*10])
    return np.concatenate(out)
a=np.r_[np.zeros(6),x0]
lb=np.r_[[-1.5]*3,[-12.]*3,lo];ub=np.r_[[1.5]*3,[12.]*3,hi]
def exact(Y):
    T=Y[f];pairs=wh.intersection_pairs(T);sp=[(i,k) for i,k in TriangleHash(T,1.).intersection_pairs(T) if i<k and not np.intersect1d(f[i],f[k]).size]
    pads=anatomical_pad_metrics(Y,f,rubber,padids)
    return {'wheel_pairs':len(pairs),'self_pairs':len(sp),'wheel_groups':dict(Counter(str(A['wheel_groups'][k]) for i,k in pairs)),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in sp)),'pads':pads,'thumb_rest_error_cm':float(np.linalg.norm(Y[pad]-rest_goal))}
def ok(m):
    return not m['wheel_pairs'] and not m['self_pairs'] and all(m['pads'][k]['rubber_gap_cm']<=.3 and (m['pads'][k]['pad_normal_toward_rubber_dot'] or 0)>0 for k in ('ring','index'))
def jac(x,goal):
    cols=[]
    for k in range(len(x)):
        u=x.copy();v=x.copy();e=.007 if k<3 else .12
        u[k]=min(ub[k],x[k]+e);v[k]=max(lb[k],x[k]-e)
        cols.append((res(u,goal)-res(v,goal))/(u[k]-v[k]))
    return np.column_stack(cols)
proof={'source':'Actual measured wheel, earlier verified ring/index, previous thumb inner grip target. No body/hand/rim scaling.','initial':exact(V0)}
print('initial',proof['initial']['thumb_rest_error_cm'],flush=True)
best=a.copy();bm=proof['initial'];hist=[]
# Two deterministic stages, not repeated blind pose trials. First inner
# target half-way, then target proper. Exact check every endpoint.
for frac in (.5,1.):
    goal=V0[pad]+frac*(rest_goal-V0[pad])
    sol=least_squares(lambda x:res(x,goal),best,jac=lambda x:jac(x,goal),bounds=(lb,ub),x_scale=np.r_[[.5]*3,[8.]*8],max_nfev=18,ftol=1e-3,xtol=1e-3)
    cand=sol.x;Y,_=fit(cand);m=exact(Y)
    hist.append({'target_fraction':frac,'candidate':cand.tolist(),'exact':m,'cost':float(sol.cost)})
    print('stage',frac,'gap',m['thumb_rest_error_cm'],'wheel',m['wheel_groups'],'self',m['self_groups'],'elapsed',round(time.monotonic()-start,1),flush=True)
    # Search only between the previous exact feasible point and this proposal,
    # not more solver runs if a stage is rejected.
    for f0 in (1.,.75,.5,.25):
        x=best+f0*(cand-best);Y,_=fit(x);m=exact(Y)
        if ok(m) and m['thumb_rest_error_cm']<bm['thumb_rest_error_cm']:
            best=x;bm=m;break
    if time.monotonic()-start>150:break
Y,_=fit(best);proof.update(best=best.tolist(),best_exact=bm,history=hist,seconds=round(time.monotonic()-start,3),rest_pass=bool(ok(bm) and bm['thumb_rest_error_cm']<=.3 and bm['pads']['thumb']['rubber_gap_cm']<=.3 and (bm['pads']['thumb']['pad_normal_toward_rubber_dot'] or 0)>0))
(t/'thumb-palm-rebase.json').write_text(json.dumps(proof,indent=2),encoding='utf8')
np.savez_compressed(t/'thumb-palm-rebase.npz',vertices=Y,previous_vertices=V0,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('RESULT',json.dumps({k:v for k,v in proof.items() if k!='history'}),flush=True)

