"""Little-finger actual outboard grip target. The radial-only arc drifted
inboard into the clutch paddle despite its original nearest rubber point
being outboard of the paddle. Pin the pad to the actual measured outboard
rubber point and constrain skin to route outside the paddle, with all
three previously passed digits held fixed."""
from pathlib import Path
s=Path(__file__).with_name('solve_little_linked_radius_arc.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('from scipy.optimize import brentq')])
from scipy.optimize import least_squares
h=json.loads((t/'little-linked-radius-arc.json').read_text())
x0=np.array(h['best_x_deg']);pad=int(padids['little']);p=fixed[pad];q,gap=nearest_surface(p,rubber);toward=unit(q-p);goal=q-toward*.10
paddle=wheel[A['wheel_groups']=='rear_clutch_narrow'];mn=paddle.min((0,1));mx=paddle.max((0,1))
print('measured outboard target',q.tolist(),'clutch min y',mn[1],flush=True)
assert goal[1]<mn[1]
# Use actual ring/little skin and all wheel surfaces for exact final gate.
ff=f[np.any(affected0[f],axis=1)];patch=f[np.any(f==pad,axis=1)]
def m0(Y):
    T=Y[f];pairs=wh.intersection_pairs(T);ps=[(i,k)for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size];pads=anatomical_pad_metrics(Y,f,rubber,padids)
    return {'wheel_pairs':len(pairs),'self_pairs':len(ps),'wheel_groups':dict(Counter(str(A['wheel_groups'][k])for i,k in pairs)),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in ps)),'pads':pads}
def ok(m):return m['wheel_pairs']==0 and m['self_pairs']==0 and all(m['pads'][k]['rubber_gap_cm']<=.3 and(m['pads'][k]['pad_normal_toward_rubber_dot'] or 0)>0 for k in ('ring','index','thumb'))
def accept(m):return ok(m) and m['pads']['little']['rubber_gap_cm']<=.3 and(m['pads']['little']['pad_normal_toward_rubber_dot'] or 0)>0
# Only when a face's X/Z bounds overlap actual paddle do we require
# outboard Y clearance. Use smooth conservative overlap weight.
def residual(x):
    Y=digit(x);T=Y[ff];a=T.min(1);b=T.max(1)
    ov=np.minimum(b[:,[0,2]]-mn[[0,2]]+.05,mx[[0,2]]+.05-a[:,[0,2]])
    weight=np.clip(ov/.15,0,1).prod(1)
    pen=np.maximum(b[:,1]-(mn[1]-.05),0)*weight
    K=Y[patch];normal=unit(np.cross(K[:,1]-K[:,0],K[:,2]-K[:,0]).sum(0))
    return np.r_[(Y[pad]-goal)*7.,(normal-toward)*1.5,pen*10.,(x-x0)*.015]
lo=np.array([0.,0.,0.,-22.,-15.]);hi=np.array([100.,68.,65.,22.,15.])
opt=least_squares(residual,x0,bounds=(lo,hi),x_scale=np.full(5,25.),max_nfev=35,ftol=2e-4,xtol=2e-4)
best=digit(x0);bm=m0(best);bx=x0.copy();history=[]
for k in range(1,16):
    x=x0+(opt.x-x0)*k/15;Y=digit(x);m=m0(Y);history.append({'fraction':k/15.,'angles_deg':x.tolist(),'exact':m})
    print(k,'little gap',m['pads']['little']['rubber_gap_cm'],'wheel',m['wheel_groups'],'self',m['self_groups'],flush=True)
    if not ok(m):break
    if m['pads']['little']['rubber_gap_cm']<bm['pads']['little']['rubber_gap_cm']:best,bm,bx=Y,m,x
    if accept(bm):break
out={'scope':'Fixed actual outboard point, geometric paddle routing, exact sampled whole-hand gates. Other three passed digits retained; not final whole hand.','target_cm':goal.tolist(),'opt_angles_deg':opt.x.tolist(),'best_angles_deg':bx.tolist(),'best_exact':bm,'history':history,'little_geometry_pass':accept(bm)}
(t/'little-outboard-grip-route.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'little-outboard-grip-route.npz',vertices=best,initial_vertices=fixed,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('RESULT',json.dumps({k:v for k,v in out.items()if k!='history'}),flush=True)
