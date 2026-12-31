"""One bounded collision-aware ring-finger solve around the exact rim.
Fixed measured wrist, original adult bone lengths and other digits. Joint
flexion is coupled (MCP/PIP/DIP), with limited MCP ab/adduction and axial roll.
A continuation path balances old bend reference and physical contact. The
independent exact full hand/whole wheel gate decides whether to keep a pose.
No repeated manual angle tuning, no build, no external dependencies."""
from pathlib import Path
import time
s=Path(__file__).with_name('correct_whole_grip_anchor_and_pad_gate.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('assert measure(base)')])
from scipy.optimize import least_squares
from scipy.spatial import cKDTree
from anatomical_hand_grip_gate import anatomical_pad_metrics,nearest_surface
start=time.monotonic()
S=np.eye(4);S[:3,:3]=C@Q@C;S[:3,3]=C@(W-Q@old_wrist)*.01
ids=[names.index(f'finger_1_{k}_R') for k in (1,2,3)]
cs=[mapping[i][0] for i in ids]
parent0=S@posed(B[cs[0]]['parent'])
local=[np.linalg.inv(posed(B[n]['parent']))@posed(n) for n in cs]
affected=(weights*np.isin(j,ids)).sum(1)>1e-9
af=np.any(affected[f],axis=1)
fi=f[af];iv=np.flatnonzero(affected)
ed=np.unique(np.sort(np.column_stack([fi.ravel(),np.roll(fi,-1,axis=1).ravel()]),axis=1),axis=0)
el=np.linalg.norm(v[ed[:,1]]-v[ed[:,0]],axis=1);el=np.maximum(el,1e-6)
targets=json.loads((D/'cc0-connected-R-hand-actual-wheel-pad-targets.json').read_text())
padids={name:int(targets[name]['new_pad_vertex']) for name in labels};pad=padids['ring']
padf=f[np.any(f==pad,axis=1)]
def pose(x):
    Rm=base_rot.copy();Tm=base_trans.copy();parent=parent0.copy()
    for k,(i,n,m) in enumerate(zip(ids,cs,local)):
        parent=parent@m
        # local +X flexion is independently verified toward the actual grip;
        # limited fan/roll at MCP only.
        e=[x[0],x[4],x[3]] if k==0 else [x[k],0.,0.]
        parent[:3,:3]=parent[:3,:3]@Rotation.from_euler('xyz',e,degrees=True).as_matrix()
        mat=parent@np.linalg.inv(rest(n));Rm[i]=C@mat[:3,:3]@C;Tm[i]=C@mat[:3,3]*100
    return skin(Rm,Tm)
assert np.max(np.linalg.norm(pose(np.zeros(5))-base,axis=1))<.0001
# All wheel triangles may be queried. Approximate nearest candidates during
# optimization only; measured exact triangle intersections are the hard gate.
class SignedSurface:
    def __init__(self,T):
        self.T=T;self.tree=cKDTree(T.mean(1))
        self.N=np.cross(T[:,1]-T[:,0],T[:,2]-T[:,0])
        self.N/=np.maximum(np.linalg.norm(self.N,axis=1,keepdims=True),1e-15)
    def distance(self,P,k=24):
        _,idx=self.tree.query(P,k=min(k,len(self.T)))
        a,b,c=self.T[idx].transpose(2,0,1,3);p=P[:,None,:]
        ab=b-a;ac=c-a;n=np.cross(ab,ac);nn=(n*n).sum(2);pp=p-a
        q=p-((pp*n).sum(2)/np.maximum(nn,1e-15))[...,None]*n
        d=q-a;r00=(ab*ab).sum(2);r01=(ab*ac).sum(2);r11=(ac*ac).sum(2);den=r00*r11-r01*r01
        u=(r11*(d*ab).sum(2)-r01*(d*ac).sum(2))/np.maximum(den,1e-15)
        w=(r00*(d*ac).sum(2)-r01*(d*ab).sum(2))/np.maximum(den,1e-15)
        dd=np.where((u>=0)&(w>=0)&(u+w<=1)&(nn>1e-15),((q-p)**2).sum(2),np.inf)
        for x,y in ((a,b),(b,c),(c,a)):
            e=y-x;f0=np.clip(((p-x)*e).sum(2)/np.maximum((e*e).sum(2),1e-15),0,1)
            g=x+f0[...,None]*e;new=((p-g)**2).sum(2);m=new<dd
            q=np.where(m[...,None],g,q);dd=np.minimum(new,dd)
        ii=dd.argmin(1);ii0=np.arange(len(P));qq=q[ii0,ii];nn0=self.N[idx[ii0,ii]]
        return np.sqrt(dd[ii0,ii])*np.where(((P-qq)*nn0).sum(1)<0,-1.,1.)
ws=SignedSurface(wheel)
# Non-adjacent fixed digit surfaces. Palm/web edges are excluded from this
# approximate barrier because they belong to the same connected shell.
# They remain included in the exact final self-intersection check.
static=np.array([not af[k] and face_labels[k] in ('little','middle','index','thumb') for k in range(len(f))])
ss=SignedSurface(base[f[static]])
# Keep the original seam/near contacts; never force artificial separation.
sample_faces=fi
def samples(Y):
    T=Y[sample_faces]
    return np.concatenate([Y[iv],T.mean(1),.5*(T[:,0]+T[:,1]),.5*(T[:,1]+T[:,2]),.5*(T[:,2]+T[:,0])])
baseline_samples=samples(base)
wbaseline=ws.distance(baseline_samples)
sbaseline=ss.distance(baseline_samples)
# Avoid negative signed values at seams already proven collision-free.
# Baseline lower bound is -0.02cm only where the closest-face sign is negative.
wlim=np.minimum(.035,wbaseline-.005);slim=np.minimum(.025,sbaseline-.005)
print('Preflight',len(iv),'ring-weighted vertices',len(sample_faces),'affected faces',len(baseline_samples),'surface samples',flush=True)
old_angles=np.array([75.,52.,30.,0.,0.]) # old retarget reference only, not imposed
lo=np.array([-5.,-.5,-.5,-22.,-15.]);hi=np.array([105.,100.,75.,22.,15.])
count=0
def residual(x,stage):
    global count
    count+=1
    Y=pose(x);P=samples(Y);wd=ws.distance(P);sd=ss.distance(P)
    q,gap=nearest_surface(Y[pad],rubber);pn=unit(np.cross(Y[padf[:,1]]-Y[padf[:,0]],Y[padf[:,2]]-Y[padf[:,0]]).sum(0))
    toward=unit(q-Y[pad])
    target=q-toward*.10
    # Increase contact objective only along collision constrained continuation;
    # every sampled face/edge and all ring vertices contribute clearance.
    v0=(Y[pad]-target)*(2.+5.*stage)
    v1=(pn-toward)*(.25+.6*stage)
    wpen=np.maximum(wlim-wd,0.)*12.
    spen=np.maximum(slim-sd,0.)*7.
    rat=np.linalg.norm(Y[ed[:,1]]-Y[ed[:,0]],axis=1)/el
    distortion=np.r_[np.maximum(rat-1.5,0),np.maximum(.65-rat,0)]*.3
    prior=(x-old_angles*stage)*.012
    return np.r_[v0,v1,wpen,spen,distortion,prior]
def exact(Y):
    pairs=wh.intersection_pairs(Y[f]);selfp=[(i,k) for i,k in TriangleHash(Y[f],1.).intersection_pairs(Y[f]) if i<k and not np.intersect1d(f[i],f[k]).size]
    m=anatomical_pad_metrics(Y,f,rubber,padids)['ring']
    return {'wheel_pairs':len(pairs),'self_pairs':len(selfp),'ring_pad':m,'hit_groups':dict(Counter(str(A['wheel_groups'][k]) for i,k in pairs))}
initial=exact(base);assert initial['wheel_pairs']==0 and initial['self_pairs']==0
# Deterministic one-pass contact continuation. Retain only verified feasible
# stages. Exact geometry, not objective score, establishes acceptance.
history=[];x=np.zeros(5);best=base;bestx=x.copy();bestm=initial
for stage in (.22,.45,.70,1.):
    if time.monotonic()-start>105:break
    fun=lambda y:residual(y,stage)
    def jac(y):
        # Absolute angular differencing; the old relative step at a bound stalled at zero.
        out=[]
        for k in range(len(y)):
            a=y.copy();b=y.copy();a[k]=min(hi[k],y[k]+.1);b[k]=max(lo[k],y[k]-.1)
            out.append((fun(a)-fun(b))/(a[k]-b[k]))
        return np.column_stack(out)
    opt=least_squares(fun,x,jac=jac,x_scale=np.full(5,30.),bounds=(lo,hi),max_nfev=23,ftol=3e-4,xtol=3e-4)
    Y=pose(opt.x);m=exact(Y)
    history.append({'stage':stage,'x_deg':opt.x.tolist(),'nfev':opt.nfev,'cost':float(opt.cost),'exact':m})
    print('stage',stage,'angles',np.round(opt.x,2),'exact',m,'elapsed',round(time.monotonic()-start,2),flush=True)
    x=opt.x
    if m['wheel_pairs']==0 and m['self_pairs']==0 and m['ring_pad']['rubber_gap_cm']<bestm['ring_pad']['rubber_gap_cm']:
        best=Y;bestx=x.copy();bestm=m
    if bestm['ring_pad']['rubber_gap_cm']<=.3 and (bestm['ring_pad']['pad_normal_toward_rubber_dot'] or 0)>0:break
result={'scope':'Ring only, fixed wrist and other fingers. Approximate signed collision barriers during one bounded coupled solve; exact full hand/whole wheel checks on every stage. Not an accepted whole-hand grasp.','initial':initial,'best_exact':bestm,'best_x_deg':bestx.tolist(),'history':history,'objective_calls':count,'seconds':round(time.monotonic()-start,3),'ring_geometry_pass':bool(bestm['wheel_pairs']==0 and bestm['self_pairs']==0 and bestm['ring_pad']['rubber_gap_cm']<=.3 and (bestm['ring_pad']['pad_normal_toward_rubber_dot'] or 0)>0)}
(t/'ring-coupled-contact-solve.json').write_text(json.dumps(result,indent=2),encoding='utf8')
np.savez_compressed(t/'ring-coupled-contact-solve.npz',vertices=best,initial_vertices=base,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print(json.dumps({k:v for k,v in result.items() if k!='history'}),flush=True)
