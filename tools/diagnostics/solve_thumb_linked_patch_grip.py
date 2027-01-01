"""Thumb opposition plus MCP/IP flexion on the existing ring and index
passed mesh. Use the anatomical pad patch and exact measured rubber,
not any-nearby-vertex distance. Preserve body, wrist and other digits."""
from pathlib import Path
s=Path(__file__).with_name('solve_middle_linked_radius_arc.py').read_text(encoding='utf-8-sig')
q=s[:s.index('assert np.max(np.linalg.norm(digit')].replace("lab='middle';ids=[names.index(f'finger_2_{k}_R')","lab='index';ids=[names.index(f'finger_3_{k}_R')").replace('    return skin(Rm,Tm)','    return Rm,Tm')
exec(q)
from scipy.optimize import least_squares
index=json.loads((t/'index-linked-small-flexion.json').read_text());R0,T0=digit(np.array(index['angles_deg']));Y0=skin(R0,T0)
assert np.max(np.linalg.norm(Y0-np.load(t/'index-linked-small-flexion.npz')['vertices'],axis=1))<.0001
pad=int(padids['thumb']);thumbids=[names.index(f'thumb_{k}_R')for k in (1,2,3)];mats=[]
for i in thumbids:
    n=mapping[i][0];delta=np.eye(4);delta[:3,:3]=C@R0[i]@C;delta[:3,3]=C@T0[i]*.01;mats.append(delta@rest(n))
parent0=S@posed(B[mapping[thumbids[0]][0]]['parent']);local=[np.linalg.inv(parent0 if k==0 else mats[k-1])@mats[k] for k in range(3)]
def thumb_pose(x):
    Rm=R0.copy();Tm=T0.copy();parent=parent0.copy()
    for k,i in enumerate(thumbids):
        parent=parent@local[k];e=x[:3] if k==0 else [x[2+k],0.,0.];parent[:3,:3]=parent[:3,:3]@Rotation.from_euler('xyz',e,degrees=True).as_matrix()
        delta=parent@np.linalg.inv(rest(mapping[i][0]));Rm[i]=C@delta[:3,:3]@C;Tm[i]=C@delta[:3,3]*100
    return skin(Rm,Tm)
assert np.max(np.linalg.norm(thumb_pose(np.zeros(5))-Y0,axis=1))<.0001
# Identify the anatomical palmar patch around the established source pad,
# using only connected incident faces and their outward normal.
padfaces=f[np.any(f==pad,axis=1)];patch=np.unique(padfaces);patch=patch[(np.linalg.norm(v[patch]-v[pad],axis=1)<1.1)]
assert pad in patch
def normal(Y,i):
    T=Y[f[np.any(f==i,axis=1)]];return unit(np.cross(T[:,1]-T[:,0],T[:,2]-T[:,0]).sum(0))
patch=np.array([i for i in patch if normal(v,i)@normal(v,pad)>.4],int)
print('Anatomical thumb pad patch',patch.tolist(),flush=True)
def metric(Y):
    T=Y[f];pairs=wh.intersection_pairs(T);sp=[(i,k)for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size];pads=anatomical_pad_metrics(Y,f,rubber,padids)
    allg=[nearest_surface(Y[i],rubber)[1] for i in patch]
    return {'wheel_pairs':len(pairs),'self_pairs':len(sp),'wheel_groups':dict(Counter(str(A['wheel_groups'][k])for i,k in pairs)),'self_groups':dict(Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in sp)),'pads':pads,'thumb_pad_patch_gap_cm':allg}
# Actual grip target: positive finger-pad faces toward measured rubber
# plus several neighboring source pad points, with MCP/IP bent together.
# Distal flexion regularizer follows the earlier measured thumb pose rather
# than inventing large closing angles.
def residual(x):
    Y=thumb_pose(x);res=[]
    for i in patch:
        p=Y[i];q,g=nearest_surface(p,rubber);dir=unit(q-p);n=normal(Y,i)
        res.extend((p-(q-dir*.10))*(4. if i==pad else 1.2))
        res.extend((n-dir)*(.7 if i==pad else .18))
    res.extend((x-np.array([0.,0.,0.,2.,4.]))*.025)
    return np.asarray(res)
lo=np.array([-12.,-10.,-12.,-8.,0.]);hi=np.array([15.,10.,12.,20.,25.])
xstart=np.array([.1,0.,0.,.2,.2])
opt=least_squares(residual,xstart,bounds=(lo,hi),x_scale=np.full(5,10.),max_nfev=35,ftol=2e-4,xtol=2e-4)
# One exact continuation from the known safe pose toward the proposed
# thumb grip; if a collision appears, stop and retain last safe checkpoint.
best=Y0;bm=metric(best);bx=np.zeros(5);history=[]
def ok(m):return m['wheel_pairs']==0 and m['self_pairs']==0 and all(m['pads'][k]['rubber_gap_cm']<=.3 and(m['pads'][k]['pad_normal_toward_rubber_dot'] or 0)>0 for k in ('ring','index'))
def quality(m):return m['pads']['thumb']['rubber_gap_cm']+.2*np.mean(m['thumb_pad_patch_gap_cm'])
for k in range(1,11):
    x=opt.x*k/10;Y=thumb_pose(x);m=metric(Y);history.append({'fraction':k/10,'x_deg':x.tolist(),'metric':m})
    if not ok(m):break
    if quality(m)<quality(bm):best,bm,bx=Y,m,x
out={'scope':'One thumb CMC opposition plus MCP/IP flexion linked solve. Ring/index static pass preserved. Anatomical pad patch, exact complete hand and wheel gate; visual/full hand/dynamics pending.','initial':metric(Y0),'patch_vertex_ids':patch.tolist(),'opt_angles_deg':opt.x.tolist(),'best_angles_deg':bx.tolist(),'best_exact':bm,'history':history,'thumb_geometry_pass':bool(ok(bm) and bm['pads']['thumb']['rubber_gap_cm']<=.3 and (bm['pads']['thumb']['pad_normal_toward_rubber_dot'] or 0)>0)}
(t/'thumb-linked-patch-grip.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'thumb-linked-patch-grip.npz',vertices=best,initial_vertices=Y0,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'])
print(json.dumps({k:v for k,v in out.items()if k!='history'}),flush=True)
