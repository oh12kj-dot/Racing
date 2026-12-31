"""Use exact self-intersection witnesses from the coupled ring solve.
The previous approximated static surface barrier missed pairs whose two
triangles both move. Add separating-axis constraints on the actual nearby
nonadjacent triangle pairs, preserving the existing wheel contact objective.
One capped refinement; exact whole-hand/full-wheel checks remain authoritative."""
from pathlib import Path
s=Path(__file__).with_name('solve_ring_coupled_contact.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('initial=exact(base)')])
prior=json.loads((t/'ring-coupled-contact-solve.json').read_text())
x0=np.array(prior['history'][-1]['x_deg']);bad=pose(x0);BT=bad[f]
good=pose(np.array(prior['best_x_deg']))
witness=[(i,k) for i,k in TriangleHash(BT,1.).intersection_pairs(BT) if i<k and not np.intersect1d(f[i],f[k]).size]
assert len(witness)==38
# Broad phase at the measured problematic pose. Add near pairs, not only
# exact intersections, so the ring cannot simply move into the next face.
ii,kk=np.triu_indices(len(f),1);mask=(af[ii]|af[kk]);ii=ii[mask];kk=kk[mask]
bb0=BT.min(1);bb1=BT.max(1)
near=np.all((bb0[ii]<=bb1[kk]+.35)&(bb0[kk]<=bb1[ii]+.35),axis=1)
ii=ii[near];kk=kk[near]
adj=np.any(f[ii,:,None]==f[kk,None,:],axis=(1,2));ii=ii[~adj];kk=kk[~adj]
pairs=np.c_[ii,kk]
assert all((i,k) in set(map(tuple,pairs)) for i,k in witness)
def sat(V):
    A0=V[f[ii]];B0=V[f[kk]];e=A0[:,[1,2,0]]-A0;g=B0[:,[1,2,0]]-B0
    na=np.cross(e[:,0],e[:,1]);nb=np.cross(g[:,0],g[:,1])
    axes=np.concatenate([na[:,None],nb[:,None],np.cross(e[:,:,None,:],g[:,None,:,:]).reshape(-1,9,3),np.cross(e,na[:,None,:]),np.cross(g,nb[:,None,:])],axis=1)
    norm=np.linalg.norm(axes,axis=2);ax=axes/np.maximum(norm[...,None],1e-12)
    pa=np.einsum('mki,mni->mkn',A0,ax);pb=np.einsum('mki,mni->mkn',B0,ax)
    sep=np.maximum(pa.min(1)-pb.max(1),pb.min(1)-pa.max(1))
    sep=np.where(norm>1e-10,sep,-np.inf)
    return sep.max(1)
old_sat=sat(bad);good_sat=sat(good);wset=set(witness);wi=np.array([(i,k) in wset for i,k in pairs])
assert np.all(old_sat[wi]<=1e-5),float(old_sat[wi].max())
# Existing exact-pass pose sets the allowed seam baseline. All original
# intersection witnesses require positive separation, including co-moving
# triangles. No reduction of geometric acceptance.
limit=np.minimum(.025,np.maximum(0.,good_sat));limit=np.where(good_sat<0,good_sat-1e-6,limit)
limit[wi]=.015
counts=Counter('/'.join(sorted([face_labels[i],face_labels[k]])) for i,k in witness)
print('Active pairs',len(ii),'witness',dict(counts),'initial SAT mm min',float(old_sat[wi].min()*10),flush=True)
def fun(x):
    Y=pose(x)
    # exact triangle separating axes complement the prior sampled surface barrier
    penalty=np.maximum(limit-sat(Y),0.)*30.
    return np.r_[residual(x,1.),penalty]
def jac(y):
    out=[]
    for k in range(len(y)):
        a=y.copy();b=y.copy();a[k]=min(hi[k],y[k]+.1);b[k]=max(lo[k],y[k]-.1)
        out.append((fun(a)-fun(b))/(a[k]-b[k]))
    return np.column_stack(out)
opt=least_squares(fun,x0,jac=jac,x_scale=np.full(5,30.),bounds=(lo,hi),max_nfev=45,ftol=3e-4,xtol=3e-4)
Y=pose(opt.x);m=exact(Y);T=Y[f];selfp=[(i,k) for i,k in TriangleHash(T,1.).intersection_pairs(T) if i<k and not np.intersect1d(f[i],f[k]).size]
after_groups=Counter('/'.join(sorted([face_labels[i],face_labels[k]])) for i,k in selfp)
out={'scope':'One exact triangle-separation witness refinement on ring finger, fixed wrist and other digits. Not an accepted whole hand.','old_self_groups':dict(counts),'active_pairs':len(ii),'witness_pairs':len(witness),'old_min_separation_cm':float(old_sat[wi].min()),'new_min_separation_cm':float(sat(Y)[wi].min()),'old_exact':exact(bad),'new_exact':m,'new_self_groups':dict(after_groups),'x_deg':opt.x.tolist(),'nfev':opt.nfev,'objective_calls':count,'seconds':round(time.monotonic()-start,3),'ring_geometry_pass':bool(m['wheel_pairs']==0 and m['self_pairs']==0 and m['ring_pad']['rubber_gap_cm']<=.3 and (m['ring_pad']['pad_normal_toward_rubber_dot'] or 0)>0)}
(t/'ring-exact-witness-refinement.json').write_text(json.dumps(out,indent=2),encoding='utf8')
np.savez_compressed(t/'ring-exact-witness-refinement.npz',vertices=Y,initial_vertices=base,prior_vertices=bad,last_safe_vertices=good,triangles=f,wheel=wheel,wheel_groups=A['wheel_groups'],witness_pairs=np.array(witness))
print(json.dumps(out),flush=True)
