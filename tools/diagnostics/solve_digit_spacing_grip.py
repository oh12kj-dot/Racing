"""Solve both missing digit contacts with exact separating-axis constraints.
The previous signed-distance approximation stalled despite no true collision.
Use real triangle witnesses and deterministic contact IK, not more angle sweeps."""
from pathlib import Path
p=Path(__file__).with_name('solve_outboard_paddle_side_grip.py')
s=p.read_text(encoding='utf-8-sig')
exec(s[:s.index('results={}')] )
prior=json.loads((t/'outboard-paddle-side-grip.json').read_text())
prev=np.load(t/'outboard-paddle-side-grip.npz')
Rfix=prev['bone_rot'].copy();Tfix=prev['bone_trans'].copy()
initial=skin(Rfix,Tfix)
def sat(A0,B0):
    e=A0[:,[1,2,0]]-A0;g=B0[:,[1,2,0]]-B0
    na=np.cross(e[:,0],e[:,1]);nb=np.cross(g[:,0],g[:,1])
    axes=np.concatenate([na[:,None],nb[:,None],np.cross(e[:,:,None,:],g[:,None,:,:]).reshape(-1,9,3),np.cross(e,na[:,None,:]),np.cross(g,nb[:,None,:])],axis=1)
    norm=np.linalg.norm(axes,axis=2);ax=axes/np.maximum(norm[...,None],1e-12)
    pa=np.einsum('mki,mni->mkn',A0,ax);pb=np.einsum('mki,mni->mkn',B0,ax)
    sep=np.maximum(pa.min(1)-pb.max(1),pb.min(1)-pa.max(1))
    return np.where(norm>1e-10,sep,-np.inf).max(1)
results={}
for lab,source in [('middle','finger_2'),('little','finger_0')]:
    ids=[names.index(f'{source}_{k}_R') for k in (1,2,3)];cs=[mapping[i][0] for i in ids]
    parent0=S@posed(B[cs[0]]['parent']);locals0=[np.linalg.inv(posed(B[n]['parent']))@posed(n) for n in cs]
    affected=(weights*np.isin(j,ids)).sum(1)>1e-9;af=np.any(affected[f],axis=1);ai=np.flatnonzero(af)
    a=np.array(prior['results'][lab]['angles_deg']);base=skin(Rfix,Tfix)
    def trans(x):
        Rm=Rfix.copy();Tm=Tfix.copy();parent=parent0.copy()
        for k,(i,n,m0) in enumerate(zip(ids,cs,locals0)):
            parent=parent@m0;e=[x[0],x[4],x[3]] if k==0 else [x[k],0.,0.]
            parent[:3,:3]=parent[:3,:3]@Rotation.from_euler('xyz',e,degrees=True).as_matrix()
            mat=parent@np.linalg.inv(rest(n));Rm[i]=C@mat[:3,:3]@C;Tm[i]=C@mat[:3,3]*100
        return Rm,Tm
    def pose0(x):return skin(*trans(x))
    assert np.max(np.linalg.norm(base-pose0(a),axis=1))<.0001
    pad=padids[lab];pf=f[np.any(f==pad,axis=1)]
    # Previous middle target was only 0.38cm below the already closed
    # index contact: their anatomical widths cannot fit that spacing.
    # Use the actual adjacent contact interval instead. Little-finger
    # target moves outboard by its own measured distal half-width.
    rr=base[padids['ring']];ii0=base[padids['index']]
    bb='rear_mono_gear_rocker' if lab=='middle' else 'rear_clutch_narrow'
    pmin=wheel[A['wheel_groups']==bb].min((0,1))
    distal=base[dom==source+'_3_R']
    half_width=(distal[:,1].max()-distal[:,1].min())*.5
    z0=(rr[2]+ii0[2])*.5 if lab=='middle' else rr[2]-(ii0[2]-rr[2])*.5
    y0=min(float(pmin[1]-half_width-.25),-11.75)
    valid=rubber[(rubber.mean(1)[:,0]>.5)&(rubber.mean(1)[:,1]<pmin[1]-.3)]
    q,_=nearest_surface(np.array([1.8,y0,z0]),valid)
    goal=q+np.array([.12,0.,0.])
    print('derived adjacent contact target',lab,goal.tolist(),'half-width cm',float(half_width),flush=True)
    lo=np.array([-10.,0.,0.,-28.,-24.]);hi=np.array([100.,85.,60.,28.,24.])
    def contact(x):
        Y=pose0(x);n=unit(np.cross(Y[pf[:,1]]-Y[pf[:,0]],Y[pf[:,2]]-Y[pf[:,0]]).sum(0))
        return np.r_[(Y[pad]-goal)*10,(n-np.array([-1.,0.,0.]))*1.5,(x-a)*.015]
    def opt(fun,x,maxn):
        def jac(y):
            z=[]
            for k in range(5):
                u=y.copy();v=y.copy();u[k]=min(hi[k],y[k]+.12);v[k]=max(lo[k],y[k]-.12);z.append((fun(u)-fun(v))/(u[k]-v[k]))
            return np.column_stack(z)
        return least_squares(fun,x,jac=jac,bounds=(lo,hi),x_scale=np.full(5,22.),max_nfev=maxn,ftol=3e-4,xtol=3e-4)
    opt0=opt(contact,a,35);bad=pose0(opt0.x);mbad=exact(bad);B0=base[f];BT=bad[f]
    print(lab,'direct target attempt',mbad['pads'][lab]['rubber_gap_cm'],'wheel',mbad['wheel_groups'],'self',mbad['self_groups'],flush=True)
    wp=wh.intersection_pairs(BT);sp=[(i,k)for i,k in TriangleHash(BT,1.).intersection_pairs(BT)if i<k and not np.intersect1d(f[i],f[k]).size]
    # Exact near triangles: witnessed crossings and all AABB-near pairs
    # attached to their affected faces at candidate. Use baseline separation
    # for existing seams, 0.15mm for actual new witnesses.
    wi,wk=np.array(wp,dtype=int).reshape(-1,2).T if len(wp) else (np.array([],int),np.array([],int))
    si,sk=np.array(sp,dtype=int).reshape(-1,2).T if len(sp) else (np.array([],int),np.array([],int))
    ww=set(map(tuple,np.array(wp,dtype=int).reshape(-1,2)))
    ss=set(sp)
    if len(wp):
        tree=cKDTree(wheel.mean(1));pair=set(ww)
        for i in sorted(set(wi)):
            candidates=tree.query(BT[i].mean(0),k=50)[1]
            pair.update((int(i),int(k))for k in candidates if np.all(BT[i].min(0)<=wheel[k].max(0)+.4) and np.all(wheel[k].min(0)<=BT[i].max(0)+.4))
        wi,wk=np.array(sorted(pair)).T
    if len(sp):
        pair=set(ss)
        for i in sorted(set(si)|set(sk)):
            for k in np.flatnonzero(np.all(BT.min(1)<=BT[i].max(0)+.35,axis=1)&np.all(BT.max(1)>=BT[i].min(0)-.35,axis=1)):
                if i!=k and not np.intersect1d(f[i],f[k]).size:pair.add(tuple(sorted((int(i),int(k)))))
        si,sk=np.array(sorted(pair)).T
    wl=np.minimum(.015,sat(B0[wi],wheel[wk])) if len(wi) else np.array([])
    sl=np.minimum(.015,sat(B0[si],B0[sk])) if len(si) else np.array([])
    if len(wi):wl[np.array([(i,k) in ww for i,k in zip(wi,wk)])]=.015
    if len(si):sl[np.array([(i,k) in ss for i,k in zip(si,sk)])]=.015
    def fun(x):
        T=pose0(x)[f]
        return np.r_[contact(x),np.maximum(wl-sat(T[wi],wheel[wk]),0)*55 if len(wi) else [],np.maximum(sl-sat(T[si],T[sk]),0)*55 if len(si) else []]
    finalx=opt(fun,opt0.x,45).x if len(wp) or len(sp) else opt0.x
    Y=pose0(finalx);m=exact(Y);bm=exact(base);best=a.copy()
    history=[]
    for frac in (1.,.75,.5,.25):
        x=a+(finalx-a)*frac;Y1=pose0(x);m1=exact(Y1);history.append({'fraction':frac,'angles':x.tolist(),'exact':m1})
        if safe(m1) and m1['pads'][lab]['rubber_gap_cm']<bm['pads'][lab]['rubber_gap_cm']:
            best=x;bm=m1;break
    Rfix,Tfix=trans(best)
    results[lab]={'direct':mbad,'witness_pairs':len(wp)+len(sp),'refined':m,'best':bm,'angles':best.tolist(),'history':history}
    print(lab,'refined',m['pads'][lab],'wheel/self',m['wheel_pairs'],m['self_pairs'],'best',bm['pads'][lab],'elapsed',round(time.monotonic()-start,2),flush=True)
Y=skin(Rfix,Tfix);final=exact(Y)
out={'scope':'Exact wheel and self separating-axis refinement of measured contact IK. Only accepted exact static endpoints retained.','results':results,'final':final,'all_five_static_pass':bool(safe(final) and all(m['rubber_gap_cm']<=.3 and (m['pad_normal_toward_rubber_dot'] or 0)>0 for m in final['pads'].values())),'seconds':round(time.monotonic()-start,3)}
(t/'digit-spacing-grip.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'digit-spacing-grip.npz',vertices=Y,previous_vertices=initial,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'],bone_rot=Rfix,bone_trans=Tfix)
print('FINAL',json.dumps({k:v for k,v in out.items() if k!='results'}),flush=True)
