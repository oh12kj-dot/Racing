"""Check ergonomic thumb reach from the current static grip.
Use actual upper front button geometry on the measured wheel. Preserve
palm, index/ring and all other joints; exact full wheel/self intersections at
each sampled checkpoint. This measures reach, NOT time, actual button
travel or an approved racing action."""
from pathlib import Path
s=Path(__file__).with_name('solve_thumb_linked_patch_grip.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('assert np.max(np.linalg.norm(thumb_pose')])
from scipy.optimize import least_squares
from anatomical_hand_grip_gate import anatomical_pad_metrics,nearest_surface
proof=json.loads((t/'thumb-linked-patch-grip.json').read_text());x0=np.array(proof['best_angles_deg']);V0=thumb_pose(x0);assert np.max(np.linalg.norm(V0-np.load(t/'thumb-linked-patch-grip.npz')['vertices'],axis=1))<.0001
pad=int(padids['thumb']);pf=f[np.any(f==pad,axis=1)]
def normal(Y):
    return unit(np.cross(Y[pf[:,1]]-Y[pf[:,0]],Y[pf[:,2]]-Y[pf[:,0]]).sum(0))
def exact_reach(Y,B0):
    T=Y[f];pairs=wh.intersection_pairs(T);ps=[(i,k)for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size];q,g=nearest_surface(Y[pad],B0)
    pads=anatomical_pad_metrics(Y,f,rubber,padids)
    return {'button_gap_cm':g,'pad_point_cm':Y[pad].tolist(),'normal_toward_button_dot':float(normal(Y)@unit(q-Y[pad])),'wheel_pairs':len(pairs),'wheel_groups':dict(Counter(str(A['wheel_groups'][k])for i,k in pairs)),'self_pairs':len(ps),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in ps)),'ring_gap_cm':pads['ring']['rubber_gap_cm'],'index_gap_cm':pads['index']['rubber_gap_cm']}
lo=np.array([-22.,-25.,-25.,-12.,0.]);hi=np.array([22.,25.,25.,35.,35.])
out={}
for name in ('front_button_00','front_button_01','front_button_02'):
    B0=wheel[A['wheel_groups']==name]
    # Actual outer face of the button cap points toward driver (-X).
    # Aim at its center, 0.8mm before contact, not inside the cap.
    center=(B0.min((0,1))+B0.max((0,1)))*.5
    pgoal=np.array([B0.min((0,1))[0]-.08,center[1],center[2]])
    ndir=np.array([1.,0.,0.])
    def residual(x):
        Y=thumb_pose(x)
        return np.r_[(Y[pad]-pgoal)*7.,(normal(Y)-ndir)*1.5,(x-x0)*.015]
    opt=least_squares(residual,x0,bounds=(lo,hi),x_scale=np.full(5,10.),max_nfev=30,ftol=2e-4,xtol=2e-4)
    initial=exact_reach(V0,B0);history=[];best=initial;bx=x0.copy()
    for k in range(1,13):
        x=x0+(opt.x-x0)*k/12;Y=thumb_pose(x);m=exact_reach(Y,B0);history.append({'fraction':k/12.,'angles_deg':x.tolist(),'exact':m})
        if m['wheel_pairs'] or m['self_pairs']:break
        if m['button_gap_cm']<best['button_gap_cm']:best=m;bx=x.copy()
    pass0=bool(best['button_gap_cm']<=.15 and best['normal_toward_button_dot']>0 and not best['wheel_pairs'] and not best['self_pairs'])
    out[name]={'target_cm':pgoal.tolist(),'initial':initial,'best':best,'best_angles_deg':bx.tolist(),'unvalidated_opt_angles_deg':opt.x.tolist(),'path':history,'reach_pass':pass0}
    print(name,'initial mm',round(initial['button_gap_cm']*10,2),'best safe mm',round(best['button_gap_cm']*10,2),'reachable',pass0,'last path',history[-1]['exact']['wheel_groups'],history[-1]['exact']['self_groups'],flush=True)
    if pass0:
        np.savez_compressed(t/(name+'-thumb-reach.npz'),vertices=thumb_pose(bx),initial_vertices=V0,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
(t/'thumb-upper-button-reach.json').write_text(json.dumps(out,indent=2),encoding='utf8')
