"""Rear-photo-guided visual refinement. KJ accepted Photo partial front.
Freeze palm/wrist, thumb and index. Refine the three lower digits against
observed rear-finger alignment in Fanatec's glove-on-paddle photograph and
Xbox Elite controller photo. The latter is an analogous grip, not F1 data."""
from pathlib import Path
s=Path(__file__).with_name('solve_whole_grasp_rebase.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('opt=least_squares(fun,xinit')])
ref=t/'real-grip-reference'
proof=json.loads((ref/'photo-guided-grasp.json').read_text())
xa=np.array(proof['candidate_results'][0]['angles']);V=pose0(xa)
assert np.max(np.linalg.norm(V-np.load(ref/'photo-guided-0.65.npz')['vertices'],axis=1))<1e-4
# Rear rendered projection, same as the displayed review.
cam=unit(np.array([1.,-.55,.12]));right=unit(np.cross(cam,[0,0,1]));up=unit(np.cross(right,cam));proj=np.column_stack((right,up))
# Observed rear reference: index near upper paddle; middle/ring ends
# approximately aligned; little slightly outboard and below. The manually
# viewed Fanatec crop has approximate tips (117,215),(110,265),(128,315)
# for middle/ring/little. Vertical pitch ~50px; shifts -7/+18px. Transfer
# relative offsets using the actual 178cm source's digit spacing, not
# another controller's absolute scale.
foto=np.array([[117.,215.],[110.,265.],[128.,315.]])
idx=V[padids['index']]@proj
Rm,Tm=matrices(xa)
roots=np.array([(Rm[chain[k][0][0]]@r[chain[k][0][0]]+Tm[chain[k][0][0]])@proj for k in ('middle','ring','little')])
pitch=float(np.mean(np.abs(np.diff(roots[:,1]))))
# Anchor the middle tip just inward of the retained index, then use
# photo-observed tip spacing and lateral shape of the curved digits.
anchor=(V[padids['middle']]@proj).copy()
achieved=json.loads((ref/'rear-photo-guided-grasp.json').read_text())
anchor[1]=achieved['new_rear_cm'][0][1]
# The photo's rows remain distinct; don't fit ring to an infeasible middle
# location. Measured source MCP pitch is an approximate 1.87cm.
scale=pitch/50.
goal2=anchor+np.column_stack(((foto[:,0]-foto[0,0])*scale,-(foto[:,1]-foto[0,1])*scale))
names3=('middle','ring','little');ids3=np.array([padids[k]for k in names3])
ix=np.array([k for lab in names3 for k in range(6+5*ordered.index(lab),11+5*ordered.index(lab))])
# Keep all front-near visible points as prior while doing rear work.
# Wrist/palm, thumb and index transforms are unchanged exactly.
digits3=[i for k in names3 for i in chain[k][0]]
affected=(weights*np.isin(j,digits3)).sum(1)>1e-9
front=np.flatnonzero(affected & (V[:,0]<-.6))
mask=(weights*np.isin(j,digits3)).sum(1)>1e-9
faces3=f[np.any(mask[f],axis=1)]
p0=np.concatenate([V[mask],V[faces3].mean(1)])
wheelS=SignedSurface(wheel);floor2=np.minimum(.015,wheelS.distance(p0,k=10)-.005)
v0=xa[ix];lb=lo[ix];ub=hi[ix]
def expand(v):
 x=xa.copy();x[ix]=v;return x
def f0(v):
    Y=pose0(expand(v));pts0=np.concatenate([Y[mask],Y[faces3].mean(1)])
    # Follow the rear visible landmarks while preserving front-visible
    # shape and avoiding an artificial tightly clenched closed fist.
    rear2=Y[ids3]@proj
    # Check visible projected spacing of distal pads and PIP/DIP chain.
    mr=[]
    Rm,Tm=matrices(expand(v))
    for k in names3:
        j0=chain[k][0]
        mr.append(np.array([(Rm[i]@r[i]+Tm[i])@proj for i in j0[1:]]))
    mr=np.array(mr)
    sep=np.r_[np.maximum(pitch*.75-(rear2[:-1,1]-rear2[1:,1]),0),
              np.maximum(pitch*.60-(mr[:-1,:,1]-mr[1:,:,1]),0).ravel()]
    wd=wheelS.distance(pts0,k=10)
    return np.r_[(rear2-goal2).ravel()*6,sep*12,(Y[ids3,0]-V[ids3,0])*1.5,
        (Y[front,1:]-V[front,1:]).ravel()*4,
        np.maximum(floor2-wd,0)*4.,(v-v0)*.035]
def jac0(y):
 cols=[]
 for k in range(len(y)):
    a=y.copy();b=y.copy();a[k]=min(ub[k],y[k]+.15);b[k]=max(lb[k],y[k]-.15)
    cols.append((f0(a)-f0(b))/(a[k]-b[k]))
 return np.column_stack(cols)
opt=least_squares(f0,v0,jac=jac0,bounds=(lb,ub),x_scale=np.full(len(v0),15.),max_nfev=26,ftol=7e-4,xtol=7e-4)
Y=pose0(expand(opt.x))
m=exact(Y)
# Preserve the original front comparison with an independently measured
# thumb/index vertex displacement. This is a visual iteration only.
other=~mask;before=exact(V);print('rear photo goals',goal2.tolist(),'before', (V[ids3]@proj).tolist(),'after',(Y[ids3]@proj).tolist(),flush=True)
out={'photo_sources':json.loads((ref/'rear-source.json').read_text()),'manual_rear_photo_tip_pixels':foto.tolist(),
 'prior_front':'KJ approved photo-guided partial; wrist/thumb/index transforms held fixed',
 'projected_target_cm':goal2.tolist(),'prior_rear_cm':(V[ids3]@proj).tolist(),'new_rear_cm':(Y[ids3]@proj).tolist(),
 'max_unchanged_region_delta_cm':float(np.max(np.linalg.norm(Y[other]-V[other],axis=1))),
 'front_near_vertex_max_delta_cm':float(np.max(np.linalg.norm(Y[front]-V[front],axis=1)))if len(front) else 0.,
 'initial_exact':before,'new_exact':m,'candidate_x':expand(opt.x).tolist(),'seconds':round(time.monotonic()-start,2)}
(ref/'rear-photo-spacing-grasp.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(ref/'rear-photo-spacing-grasp.npz',vertices=Y,previous_vertices=V,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print('wheel/self',before['wheel_pairs'],before['self_pairs'],'->',m['wheel_pairs'],m['self_pairs'],'front max cm',out['front_near_vertex_max_delta_cm'],'other max cm',out['max_unchanged_region_delta_cm'],'seconds',out['seconds'],flush=True)
