"""One whole-grasp retarget: jointly rebase wrist/palm and all five digit
joint chains; measured adult mesh and wheel remain unchanged. Prior
fixed-anchor and fixed-neighbor attempts were rejected. Exact static
geometry plus pad proof required; no shipping candidate on failure."""
from pathlib import Path
s=Path(__file__).with_name('solve_little_linked_radius_arc.py').read_text(encoding='utf-8-sig')
exec(s[:s.index("lab='little';ids")])
from scipy.optimize import least_squares
from scipy.spatial import cKDTree
s=Path(__file__).with_name('solve_ring_coupled_contact.py').read_text(encoding='utf-8-sig')
exec(s[s.index('class SignedSurface:'):s.index('ws=SignedSurface(wheel)')])
from anatomical_hand_grip_gate import anatomical_pad_metrics,nearest_surface
import time
start=time.monotonic();Vinit=np.load(t/'outboard-paddle-side-grip.npz')['vertices']
prior=json.loads((t/'outboard-paddle-side-grip.json').read_text())
ring=json.loads((t/'ring-coupled-paddle-envelope.json').read_text())
idx=json.loads((t/'index-linked-small-flexion.json').read_text())
th=json.loads((t/'thumb-linked-patch-grip.json').read_text())
ordered=['little','ring','middle','index','thumb']
chain={}
for name,src in zip(ordered,('finger_0','finger_1','finger_2','finger_3','thumb')):
    ids1=[names.index(f'{src}_{k}_R') for k in (1,2,3)];cs1=[mapping[i][0] for i in ids1]
    if name=='thumb':
        # thumb chain reconstruct exactly the verified custom thumb local frame.
        # Its baseline transforms are not the original saved trial's thumb frame.
        Rs,Ts=fixedrot,fixedtrans
        # Reconstruct local chain from thumb's neutral pose returned by earlier
        # ring/index + thumb reconstruction; compensate previous local angle.
        xth=np.array(th['best_angles_deg'])
        mats1=[]
        for i,n in zip(ids1,cs1):
            d=np.eye(4);d[:3,:3]=C@Rs[i]@C;d[:3,3]=C@Ts[i]*.01;mats1.append(d@rest(n))
        parent1=S@posed(B[cs1[0]]['parent'])
        locs=[]
        for k,m0 in enumerate(mats1):
            l=np.linalg.inv(parent1 if k==0 else mats1[k-1])@m0
            e=xth[:3] if k==0 else [xth[2+k],0.,0.]
            l[:3,:3]=l[:3,:3]@Rotation.from_euler('xyz',e,degrees=True).as_matrix().T
            locs.append(l)
    else:
        parent1=S@posed(B[cs1[0]]['parent']);locs=[np.linalg.inv(posed(B[n]['parent']))@posed(n) for n in cs1]
    chain[name]=(ids1,cs1,parent1,locs)
xinit=np.r_[np.zeros(6),prior['results']['little']['angles_deg'],ring['best_x_deg'],prior['results']['middle']['angles_deg'],idx['angles_deg'],th['best_angles_deg']]
def matrices(x):
    Rm=base_rot.copy();Tm=base_trans.copy()
    for l,name in enumerate(ordered):
        ids1,cs1,parent1,locs=chain[name];parent=parent1.copy();a=x[6+5*l:11+5*l]
        for k,(i,n,loc) in enumerate(zip(ids1,cs1,locs)):
            parent=parent@loc
            e=(a[:3] if k==0 else [a[2+k],0.,0.]) if name=='thumb' else ([a[0],a[4],a[3]] if k==0 else [a[k],0.,0.])
            parent[:3,:3]=parent[:3,:3]@Rotation.from_euler('xyz',e,degrees=True).as_matrix()
            delta=parent@np.linalg.inv(rest(n));Rm[i]=C@delta[:3,:3]@C;Tm[i]=C@delta[:3,3]*100
    M=Rotation.from_rotvec(np.deg2rad(x[3:6])).as_matrix()
    return M@Rm,(Tm-W)@M.T+W+x[:3]
def pose0(x):return skin(*matrices(x))
base=pose0(xinit)
err=float(np.max(np.linalg.norm(base-Vinit,axis=1)));print('reconstructed prior cm',err,flush=True);assert err<.0001
wheelS=SignedSurface(wheel)
pids=np.array([padids[k]for k in ordered])
pf=[f[np.any(f==i,axis=1)]for i in pids]
goal=[]
rr=base[padids['ring']];ii0=base[padids['index']]
for lab in ordered:
    if lab=='thumb':q=np.array(json.loads((t/'thumb-inner-rest-and-button-path.json').read_text())['rest_target_cm'])
    elif lab in ('ring','index'):
        p=base[padids[lab]];b,g=nearest_surface(p,rubber);q=b+unit(p-b)*.14
    else:
        gname='rear_mono_gear_rocker' if lab=='middle' else 'rear_clutch_narrow'
        pmin=wheel[A['wheel_groups']==gname].min((0,1));src='finger_2' if lab=='middle' else 'finger_0'
        distal=base[dom==src+'_3_R'];half=(distal[:,1].max()-distal[:,1].min())*.5
        z0=(rr[2]+ii0[2])*.5 if lab=='middle' else rr[2]-(ii0[2]-rr[2])*.5
        y0=min(float(pmin[1]-half-.25),-11.75)
        sub=rubber[(rubber.mean(1)[:,0]>.5)&(rubber.mean(1)[:,1]<pmin[1]-.3)]
        q,_=nearest_surface(np.array([1.8,y0,z0]),sub);q+=np.array([.12,0.,0.])
    goal.append(q)
goal=np.array(goal);print('targets',goal.tolist(),flush=True)
# Sampling keeps the expensive operation bounded: all actual hand vertices,
# every third face centroid. The exact proof includes all triangles.
samplef=f[::3]
def pts(Y):return np.concatenate([Y,Y[samplef].mean(1)])
floor=np.minimum(.015,wheelS.distance(pts(base),k=10)-.008)
# Closest pure palm patch keeps hand supported, not merely floating pads.
palm=np.flatnonzero(dom=='hand_R');pdist=[nearest_surface(base[i],rubber)[1] for i in palm];palm=palm[np.argsort(pdist)[:6]]
palmgoal=np.array([nearest_surface(base[i],rubber)[0] for i in palm])
# Target normal orientations consistent with where each pad faces actual rubber.
normgoal=[]
for lab,q in zip(ordered,goal):
    a,g=nearest_surface(q,rubber);normgoal.append(unit(a-q))
normgoal=np.array(normgoal)
lo=np.r_[[-3.]*3,[-25.]*3,np.tile([-5.,0.,0.,-28.,-24.],4),[-22.,-25.,-25.,-12.,0.]]
hi=np.r_[[3.]*3,[25.]*3,np.tile([105.,85.,60.,28.,24.],4),[22.,25.,25.,35.,35.]]
def exact(Y):
    T=Y[f];pairs=wh.intersection_pairs(T);ps=[(i,k)for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size]
    pads=anatomical_pad_metrics(Y,f,rubber,padids)
    return {'wheel_pairs':len(pairs),'self_pairs':len(ps),'wheel_groups':dict(Counter(str(A['wheel_groups'][k])for i,k in pairs)),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in ps)),'pads':pads}
def fun(x):
    Y=pose0(x);norm=np.array([unit(np.cross(Y[g[:,1]]-Y[g[:,0]],Y[g[:,2]]-Y[g[:,0]]).sum(0)) for g in pf])
    wd=wheelS.distance(pts(Y),k=10)
    return np.r_[(Y[pids]-goal).ravel()*7,(norm-normgoal).ravel()*1.1,
       (Y[palm]-palmgoal).ravel()*.8,np.maximum(floor-wd,0)*4.5,
       x[:3]*.25,x[3:6]*.03,(x[6:]-xinit[6:])*.012]
def jac(y):
    cols=[]
    for k in range(len(y)):
        a=y.copy();b=y.copy();d=.015 if k<3 else .2
        a[k]=min(hi[k],y[k]+d);b[k]=max(lo[k],y[k]-d)
        cols.append((fun(a)-fun(b))/(a[k]-b[k]))
    return np.column_stack(cols)
assert np.all(xinit>=lo) and np.all(xinit<=hi)
opt=least_squares(fun,xinit,jac=jac,bounds=(lo,hi),x_scale=np.r_[[1.]*3,[15.]*(len(xinit)-3)],max_nfev=25,ftol=4e-4,xtol=4e-4)
Y=pose0(opt.x);m=exact(Y);print('whole proposal',m,'seconds',round(time.monotonic()-start,2),flush=True)
# Reject unproved candidates. A collision-free checkpoint with improved
# total pad error is diagnostic only until all five pads and dynamic gates pass.
best=xinit;bm=exact(base);history=[]
def score(m):return sum(p['rubber_gap_cm'] for p in m['pads'].values())
for frac in (1.,.75,.5,.25,.125):
    x=xinit+(opt.x-xinit)*frac;mm=exact(pose0(x));history.append({'fraction':frac,'exact':mm})
    if not mm['wheel_pairs'] and not mm['self_pairs'] and score(mm)<score(bm):best=x;bm=mm;break
out={'scope':'Whole five-digit/wrist anchor retarget; exact static hard gates. No product acceptance unless all gates pass.','initial':exact(base),'candidate':m,'best':bm,'best_x':best.tolist(),'candidate_x':opt.x.tolist(),'history':history,'seconds':round(time.monotonic()-start,3),'all_five_static_pass':bool(not bm['wheel_pairs'] and not bm['self_pairs'] and all(p['rubber_gap_cm']<=.3 and (p['pad_normal_toward_rubber_dot'] or 0)>0 for p in bm['pads'].values()))}
(t/'whole-grasp-rebase.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'whole-grasp-rebase.npz',vertices=pose0(best),previous_vertices=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'],candidate_vertices=Y)
print('FINAL',json.dumps({k:v for k,v in out.items() if k not in ('history','candidate_x','best_x')}),flush=True)
