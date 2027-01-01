"""Opening-edge lining for the actual measured boot aperture (no sole edits)."""
from pathlib import Path
import hashlib,json
import numpy as np
from scipy.spatial import ConvexHull
from road_v2_geometry import TriangleHash,SkinModel,deform_skin

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    src=p/'helmet-corrected-gear-v3.npz';cut=p/'official-male-gear-measured-open-boots-v3.npz';body=p/'official-male-clothed-body-first-v3-ankle-cuff-bind.npz'
    out=p/'official-male-gear-final-boot-entry-v3.npz';proof=out.with_suffix('.json')
    assert not out.exists() and not proof.exists()
    a=np.load(src,allow_pickle=False);g=np.load(cut,allow_pickle=False);z=np.load(body,allow_pickle=False);report=json.loads(cut.with_suffix('.json').read_text())
    V=list(g['vertices']);F=list(g['triangles']);M=list(g['materials']);J=list(g['joints']);W=list(g['weights']);U=list(g['uv'])
    vids=list(g['original_source_vertex_ids']);cids=list(g['original_canonical_vertex_ids']);fids=list(g['original_source_face_ids'])
    names=tuple(g['names']);R=dict(zip(names,g['rest_positions']));stats={};start=len(F)
    for side in 'RL':
        bone='foot_'+side;idx=names.index(bone);o=R[bone];H=ConvexHull(np.array(report['windows'][side]['hull'])).equations
        planes=np.column_stack([H[:,:2],np.zeros(len(H)),H[:,2]-.12])
        # Height of the physically retained rear sidewall, not an arbitrary
        # slot in the heel or tread; this plane only applies inside aperture.
        planes=np.r_[planes,[[0.,0.,-1.,1.5]]]
        Af=a['triangles'];tri_ids=np.flatnonzero((a['materials']==4)&np.all(np.any((a['joints'][Af]==idx)&(a['weights'][Af]>.99),axis=2),axis=1))
        keys=set();loops=[];segments=[]
        def trim(q0,q1,u0,u1,pl):
            t0=0.;t1=1.;D=q1-q0
            for N in pl:
                x=q0@N[:3]+N[3];y=D@N[:3]
                if abs(y)<1e-12:
                    if x>1e-7:return None
                elif y>0:t1=min(t1,-x/y)
                else:t0=max(t0,-x/y)
            if t1-t0<1e-7:return None
            return q0+t0*D,q0+t1*D,u0+t0*(u1-u0),u0+t1*(u1-u0)
        for i in tri_ids:
            f=Af[i];T=a['vertices'][f]-o;uv=a['uv'][f]
            for k,N in enumerate(planes):
                d=T@N[:3]+N[3];Q=[];S=[]
                if not(d.min()<=0. and d.max()>=0.):continue
                for m,n in ((0,1),(1,2),(2,0)):
                    if d[m]*d[n]<0.:
                        t=d[m]/(d[m]-d[n]);Q.append(T[m]+t*(T[n]-T[m]));S.append(uv[m]+t*(uv[n]-uv[m]))
                if len(Q)!=2:continue
                r=trim(Q[0],Q[1],S[0],S[1],np.delete(planes,k,axis=0))
                if not r:continue
                q0,q1,u0,u1=r
                key=tuple(sorted((tuple(np.round(q0,7)),tuple(np.round(q1,7)))))
                if key in keys:continue
                keys.add(key)
                # Actual leather upper lining turn-in, 0.5mm horizontal +1mm
                # down; medical protection/layer thickness is not claimed.
                inward=-N[:3]*.05+np.array([0.,0.,-.10])
                if k==len(planes)-1:inward=np.array([0.,0.,.05])
                inside=np.array([q0,q1])+inward
                new=[]
                for v,u in zip([q0,q1,*inside],[u0,u1,u0,u1]):
                    new.append(len(V));V.append(v+o);U.append(u);J.append(np.array([idx,0,0,0]));W.append(np.array([1.,0.,0.,0.]));vids.append(-1);cids.append(-1)
                # Back shading of narrow lining is covered by original material;
                # connect along exact measured source portal boundary.
                F.extend([[new[0],new[1],new[3]],[new[0],new[3],new[2]]]);M.extend([4,4]);fids.extend([-1,-1]);segments.append([q0,q1])
        assert len(segments)>10
        E=np.asarray(segments);stats[side]=dict(segments=len(E),opening_edge_length_cm=float(np.linalg.norm(E[:,1]-E[:,0],axis=1).sum()),edge_local_bounds_cm=[E.min((0,1)).tolist(),E.max((0,1)).tolist()])
    V=np.asarray(V);F=np.asarray(F);M=np.asarray(M);J=np.asarray(J);W=np.asarray(W)
    assert np.array_equal(V[:len(g['vertices'])],g['vertices']) and np.array_equal(F[:len(g['triangles'])],g['triangles'])
    data={k:g[k]for k in ('names','parent_names','rest_positions','canonical_component_axes')};data.update(vertices=V,triangles=F,materials=M,uv=np.asarray(U),joints=J,weights=W,original_source_face_ids=np.asarray(fids),original_source_vertex_ids=np.asarray(vids),original_canonical_vertex_ids=np.asarray(cids))
    np.savez_compressed(out,**data)
    wearer=SkinModel(z['vertices'],z['triangles'],z['joints'],z['weights'],tuple(z['names']),z['rest_positions'],tuple(z['parent_names']),z['materials'])
    gear=SkinModel(V,F,J,W,names,g['rest_positions'],tuple(g['parent_names']),M)
    tests={}
    for label,file in [('neutral',None),('crest','cc0-crest-upper-neutral-final-v3-proof.json')]:
        if file:
            r=json.loads((p/file).read_text());P={n:(np.asarray(x['rotation_from_reference']),np.asarray(x['position_cm']))for n,x in r['pose'].items()};q=deform_skin(wearer,P);gp=deform_skin(gear,P)
        else:q=wearer.vertices;gp=V
        tests[label]=dict(all_boot_upper=int(len(TriangleHash(gp[F[M==4]],3.).intersection_pairs(q[wearer.triangles]))),all_boot_sole=int(len(TriangleHash(gp[F[M==5]],3.).intersection_pairs(q[wearer.triangles]))))
    sha=lambda x:hashlib.sha256(x.read_bytes()).hexdigest()
    pr=dict(input_gear_sha256=sha(cut),body_sha256=sha(body),output_sha256=sha(out),edge_sides=stats,added_lining_faces=len(F)-start,old_geometry_prefix_exact=True,true_boot_cloth_contacts=tests,
        limitation='Lining visual design estimate, final motion/body/vehicle gates pending.')
    proof.write_text(json.dumps(pr,indent=2));print(json.dumps(pr))
if __name__=='__main__':main()
