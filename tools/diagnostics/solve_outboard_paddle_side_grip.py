"""Geometry-guided outboard paths for middle and little fingers.
Use the real paddle side envelope rather than the earlier over-paddle route.
Keep current accepted ring/index/thumb, adult dimensions, and all wheel parts.
Report exact contacts; never claim a failed whole hand as production-ready."""
from pathlib import Path
s=Path(__file__).with_name('solve_little_linked_radius_arc.py').read_text(encoding='utf-8-sig')
exec(s[:s.index("lab='little';ids")])
from scipy.optimize import least_squares
from scipy.spatial import cKDTree
s=Path(__file__).with_name('solve_ring_coupled_contact.py').read_text(encoding='utf-8-sig')
exec(s[s.index('class SignedSurface:'):s.index('ws=SignedSurface(wheel)')])
from anatomical_hand_grip_gate import anatomical_pad_metrics,nearest_surface
import time
start=time.monotonic()
whole=SignedSurface(wheel)
Rfix,Tfix=fixedrot.copy(),fixedtrans.copy()
initial=fixed.copy()
def exact(Y):
    T=Y[f];pairs=wh.intersection_pairs(T);ps=[(i,k)for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size]
    pads=anatomical_pad_metrics(Y,f,rubber,padids)
    return {'wheel_pairs':len(pairs),'self_pairs':len(ps),'wheel_groups':dict(Counter(str(A['wheel_groups'][k])for i,k in pairs)),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in ps)),'pads':pads}
def safe(m):return not m['wheel_pairs'] and not m['self_pairs'] and all(m['pads'][k]['rubber_gap_cm']<=.3 and (m['pads'][k]['pad_normal_toward_rubber_dot'] or 0)>0 for k in ('ring','index','thumb'))
results={}
for lab,source,paddle in [('middle','finger_2','rear_mono_gear_rocker'),('little','finger_0','rear_clutch_narrow')]:
    ids=[names.index(f'{source}_{k}_R') for k in (1,2,3)];cs=[mapping[i][0] for i in ids]
    parent0=S@posed(B[cs[0]]['parent']);locals0=[np.linalg.inv(posed(B[n]['parent']))@posed(n) for n in cs]
    affected=(weights*np.isin(j,ids)).sum(1)>1e-9;af=np.any(affected[f],axis=1);fi=f[af];iv=np.flatnonzero(affected)
    def transforms(x):
        Rm=Rfix.copy();Tm=Tfix.copy();parent=parent0.copy()
        for k,(i,n,m0) in enumerate(zip(ids,cs,locals0)):
            parent=parent@m0;e=[x[0],x[4],x[3]] if k==0 else [x[k],0.,0.]
            parent[:3,:3]=parent[:3,:3]@Rotation.from_euler('xyz',e,degrees=True).as_matrix()
            mat=parent@np.linalg.inv(rest(n));Rm[i]=C@mat[:3,:3]@C;Tm[i]=C@mat[:3,3]*100
        return Rm,Tm
    def pose_digit(x):
        return skin(*transforms(x))
    base=skin(Rfix,Tfix);assert np.max(np.linalg.norm(base-pose_digit(np.zeros(5)),axis=1))<1e-4
    pad=padids[lab];pf=f[np.any(f==pad,axis=1)]
    P=wheel[A['wheel_groups']==paddle];bmin=P.min((0,1));bmax=P.max((0,1))
    # Back surface of the actual outboard grip farther lateral than the
    # paddle. Target the closest point on this measured surface, not a
    # guessed angular endpoint.
    co=rubber.mean(1);rrub=rubber[(co[:,0]>.5)&(co[:,1]<bmin[1]-.4)]
    q,_=nearest_surface(np.array([1.8,min(base[pad,1],bmin[1]-.7),base[pad,2]]),rrub)
    goal=q+np.array([.12,0.,0.])
    prev=json.loads((t/(lab+'-linked-radius-arc.json')).read_text())
    a=np.array(prev['best_x_deg']);Y=pose_digit(a);m=exact(Y)
    if not safe(m):a=np.zeros(5);Y=base;m=exact(Y)
    static=SignedSurface(base[f[~af]])
    def sample_points(Y):
        T=Y[fi]
        return np.concatenate([Y[iv],T.mean(1)])
    startpts=sample_points(Y);wf=np.minimum(.02,whole.distance(startpts,k=12)-.005)
    sf=np.minimum(.015,static.distance(startpts,k=12)-.005)
    def residual(x):
        V1=pose_digit(x);T=V1[fi];mp=T.min(1);mx=T.max(1);pts=sample_points(V1)
        # For faces occupying the paddle's X/Z span, the lateral route
        # must remain outside its complete measured outboard edge.
        ox=np.maximum(0,np.minimum(mx[:,0],bmax[0]+.05)-np.maximum(mp[:,0],bmin[0]-.05))
        oz=np.maximum(0,np.minimum(mx[:,2],bmax[2]+.05)-np.maximum(mp[:,2],bmin[2]-.05))
        envelope=np.maximum(mx[:,1]-(bmin[1]-.05),0)*np.clip(ox*10,0,1)*np.clip(oz*10,0,1)
        n=unit(np.cross(V1[pf[:,1]]-V1[pf[:,0]],V1[pf[:,2]]-V1[pf[:,0]]).sum(0))
        return np.r_[(V1[pad]-goal)*9,(n-np.array([-1.,0.,0.]))*1.2,envelope*10,
            np.maximum(wf-whole.distance(pts,k=12),0)*8,np.maximum(sf-static.distance(pts,k=12),0)*8,
            (x-a)*.025]
    lo=np.array([-10.,0.,0.,-25.,-20.]);hi=np.array([105.,85.,55.,25.,20.])
    def jac(x):
        cols=[]
        for k in range(5):
            u=x.copy();v=x.copy();u[k]=min(hi[k],x[k]+.15);v[k]=max(lo[k],x[k]-.15)
            cols.append((residual(u)-residual(v))/(u[k]-v[k]))
        return np.column_stack(cols)
    opt=least_squares(residual,a,jac=jac,bounds=(lo,hi),x_scale=np.full(5,22.),max_nfev=35,ftol=1e-3,xtol=1e-3)
    # Accept only exact collision-free improvement; preserve earlier contacts.
    best=a.copy();bm=m;history=[]
    for frac in (1.,.75,.5,.25):
        x=a+(opt.x-a)*frac;Y1=pose_digit(x);m1=exact(Y1);history.append({'fraction':frac,'angles_deg':x.tolist(),'exact':m1})
        if safe(m1) and m1['pads'][lab]['rubber_gap_cm']<bm['pads'][lab]['rubber_gap_cm']:best=x;bm=m1;break
    Rfix,Tfix=transforms(best);results[lab]={'target_cm':goal.tolist(),'initial':m,'best':bm,'angles_deg':best.tolist(),'history':history}
    print(lab,'target',goal.tolist(),'pad',bm['pads'][lab],'exact crossings',bm['wheel_pairs'],bm['self_pairs'],'proposal',history[0]['exact']['wheel_groups'],history[0]['exact']['self_groups'],'elapsed',round(time.monotonic()-start,2),flush=True)
Y=skin(Rfix,Tfix);final=exact(Y)
out={'scope':'Distinct outboard-side route around full paddle bounds. No scaling. Exact static mesh acceptance only, not runtime.','results':results,'final':final,'all_five_static_pass':bool(safe(final) and all(m['rubber_gap_cm']<=.3 and (m['pad_normal_toward_rubber_dot'] or 0)>0 for m in final['pads'].values())),'seconds':round(time.monotonic()-start,3)}
(t/'outboard-paddle-side-grip.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'outboard-paddle-side-grip.npz',vertices=Y,previous_vertices=initial,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'],bone_rot=Rfix,bone_trans=Tfix)
print('FINAL',json.dumps({k:v for k,v in out.items() if k!='results'}),flush=True)
