"""Exact geometry refinement of the jointly retargeted whole hand.
The measured close-contact proposal had zero self crossings but wheel
crossings. Enforce separating axes for every witness and near pair across
the whole wheel, rather than repeating the approximate contact solver."""
from pathlib import Path
s=Path(__file__).with_name('solve_whole_grasp_rebase.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('opt=least_squares(fun,xinit')])
s=Path(__file__).with_name('refine_outboard_grip_exact.py').read_text(encoding='utf-8-sig')
exec(s[s.index('def sat('):s.index('results={}',s.index('def sat('))] )
prior=json.loads((t/'whole-grasp-rebase.json').read_text());x0=np.array(prior['candidate_x']);bad=pose0(x0);BT=bad[f];GT=base[f]
wp=wh.intersection_pairs(BT);assert len(wp)==prior['candidate']['wheel_pairs']
# All nearby pairs, not just the crossing faces, so one wheel collision
# cannot simply be replaced by a neighboring face collision.
tree=cKDTree(wheel.mean(1))
pairs=set(map(tuple,np.asarray(wp,dtype=int).reshape(-1,2)))
for i,candidates in enumerate(tree.query(BT.mean(1),k=40)[1]):
    U=wheel[candidates];mask=np.all(BT[i].min(0)<=U.max(1)+.28,axis=1)&np.all(U.min(1)<=BT[i].max(0)+.28,axis=1)
    pairs.update((i,int(k)) for k in candidates[mask])
wi,wk=np.array(sorted(pairs)).T
wl=np.minimum(.012,np.maximum(0,sat(GT[wi],wheel[wk])))
wset=set(map(tuple,np.asarray(wp,dtype=int)));wl[np.array([(i,k) in wset for i,k in zip(wi,wk)])]=.012
# Neighboring nonadjacent faces only; self collisions were already zero.
si,sk=np.triu_indices(len(f),1)
n0=BT.min(1);n1=BT.max(1)
mask=np.all(n0[si]<=n1[sk]+.10,axis=1)&np.all(n0[sk]<=n1[si]+.10,axis=1);si,sk=si[mask],sk[mask]
adj=np.any(f[si,:,None]==f[sk,None,:],axis=(1,2));si,sk=si[~adj],sk[~adj]
sl=np.minimum(.008,np.maximum(0,sat(GT[si],GT[sk])))
print('wheel and self active pairs',len(wi),len(si),flush=True)
# Fixed separating axes from the exact safe pose would incorrectly constrain
# a finger from moving around a paddle. SAT permits movement to another side.
def residual(x):
    Y=pose0(x);T=Y[f]
    norm=np.array([unit(np.cross(Y[g[:,1]]-Y[g[:,0]],Y[g[:,2]]-Y[g[:,0]]).sum(0)) for g in pf])
    return np.r_[(Y[pids]-goal).ravel()*5,(norm-normgoal).ravel()*.8,
        (Y[palm]-palmgoal).ravel()*.45,x[:3]*.20,x[3:6]*.02,(x[6:]-x0[6:])*.010,
        np.maximum(wl-sat(T[wi],wheel[wk]),0)*85,np.maximum(sl-sat(T[si],T[sk]),0)*65]
def jac0(y):
    cols=[]
    for k in range(len(y)):
        a=y.copy();b=y.copy();d=.01 if k<3 else .15
        a[k]=min(hi[k],y[k]+d);b[k]=max(lo[k],y[k]-d)
        cols.append((residual(a)-residual(b))/(a[k]-b[k]))
    return np.column_stack(cols)
opt=least_squares(residual,x0,jac=jac0,bounds=(lo,hi),x_scale=np.r_[[1.]*3,[15.]*(len(x0)-3)],max_nfev=24,ftol=8e-4,xtol=8e-4)
Y=pose0(opt.x);m=exact(Y);print('refined',m,'seconds',round(time.monotonic()-start,2),flush=True)
best=xinit;bm=exact(base);history=[]
def score(m):return sum(p['rubber_gap_cm'] for p in m['pads'].values())
for frac in (1.,.75,.5,.25,.125):
    x=xinit+(opt.x-xinit)*frac;mm=exact(pose0(x));history.append({'fraction':frac,'exact':mm})
    if not mm['wheel_pairs'] and not mm['self_pairs'] and score(mm)<score(bm):best=x;bm=mm;break
out={'scope':'Whole-grasp exact witness refinement with all rim and nearby self pairs; static candidate only.','initial':prior['candidate'],'refined':m,'best':bm,'best_x':best.tolist(),'candidate_x':opt.x.tolist(),'history':history,'seconds':round(time.monotonic()-start,3),'all_five_static_pass':bool(not bm['wheel_pairs'] and not bm['self_pairs'] and all(p['rubber_gap_cm']<=.3 and (p['pad_normal_toward_rubber_dot'] or 0)>0 for p in bm['pads'].values()))}
(t/'whole-grasp-exact-rebase.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'whole-grasp-exact-rebase.npz',vertices=pose0(best),previous_vertices=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'],candidate_vertices=Y)
print('FINAL',json.dumps({k:v for k,v in out.items() if k not in ('history','candidate_x','best_x')}),flush=True)

