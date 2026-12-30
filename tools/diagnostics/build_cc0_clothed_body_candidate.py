"""Single official adult's physically bounded aramid outer-suit candidate.

Preserve the measured connected source anatomy and exact calibrated skeleton.
A thin multilayer cloth envelope adds visual ease outward, not body scaling.
Only hidden hands/head/feet are clipped to separately proven protection.
No naked mesh is emitted to the rendering asset. Actual body/contact and
motion checks remain external release gates.
"""
import hashlib,json,math
from pathlib import Path
import numpy as np
from scipy.spatial import ConvexHull
from cc0_hidden_anatomy_clip import clip_hidden_body

def unit(x):
    return x/max(np.linalg.norm(x),1e-12)

def cross_section(T,O,A,t):
    d=(T-O)@A-t;points=[]
    for i,j in ((0,1),(1,2),(2,0)):
        mask=d[:,i]*d[:,j]<0
        aa=T[mask,i];bb=T[mask,j];s=d[mask,i]/(d[mask,i]-d[mask,j])
        points.extend(aa+s[:,None]*(bb-aa))
    return np.asarray(points)

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    src=p/'official-male-178-topological-bind-final-v3.npz';gear=p/'calibrated-retained-equipment-v3.npz'
    out=p/'official-male-clothed-body-first-v3.npz';proof=out.with_suffix('.json')
    assert not out.exists() and not proof.exists()
    z=np.load(src,allow_pickle=False);g=np.load(gear,allow_pickle=False)
    v=z['vertices'];f=z['triangles'];mask=z['body_triangle_mask'];bf=f[mask];body=z['body_vertex_mask'];names=z['names']
    assert np.array_equal(z['rest_positions'],g['rest_positions']) and np.array_equal(z['canonical_component_axes'],g['canonical_component_axes'])
    r=dict(zip(names,z['rest_positions']))
    # Smooth outward area-weighted normals from the actual connected anatomy.
    T=v[bf];fn=np.cross(T[:,1]-T[:,0],T[:,2]-T[:,0]);norm=np.zeros_like(v)
    for k in range(3):np.add.at(norm,bf[:,k],fn)
    norm[body]/=np.linalg.norm(norm[body],axis=1)[:,None]
    # Race suit textile/underlayer approximate thickness + ease. Collar and
    # distal ankles taper down to a thin layer where protected by gear.
    t=np.full(len(v),.20)
    for side in 'RL':
        ids=z['leg_'+side+'_source_mask'];a=unit(r['shin_'+side]-r['foot_'+side]);s=(v-r['foot_'+side])@a
        taper=np.clip((s-2.5)/4.,0.,1.);t[ids]=.10+.10*taper[ids]
    nearneck=(v[:,2]>54.)&(np.abs(v[:,1])<11.)
    t[nearneck]=.12
    # A real woven cover bridges small surface ridges/valleys, not a skin-tone
    # texture over nude anatomy. Only fill outward concavities; do not compress
    # core or change shoulder circumference to meet a collision test.
    edges=np.unique(np.sort(np.column_stack([bf.ravel(),np.roll(bf,1,axis=1).ravel()]),axis=1),axis=0)
    L=np.linalg.norm(v[edges[:,0]]-v[edges[:,1]],axis=1)
    assert np.min(L)>1e-9
    # Broad garment-only ease over pelvis/front torso; no invented arms muscle.
    N=np.zeros_like(v);D=np.zeros(len(v))
    for a,b in (edges.T,edges[:,::-1].T):
        q=1./L;np.add.at(N,a,v[b]*q[:,None]);np.add.at(D,a,q)
    avg=v.copy();avg[body]=N[body]/D[body,None]
    outward=np.sum((avg-v)*norm,axis=1)
    front=np.clip((norm[:,0]-.10)/.75,0.,1.);central=np.clip((12.-abs(v[:,1]))/7.,0.,1.)
    pelvic=np.clip((v[:,2]+20.)/12.,0.,1.)*np.clip((9.-v[:,2])/6.,0.,1.)
    chest=np.clip((v[:,2]-25.)/5.,0.,1.)*np.clip((48.-v[:,2])/5.,0.,1.)
    fill=np.minimum(np.maximum(outward,0.),.55)*(pelvic*central*front+.45*chest*front)
    cloth=v+(t+fill)[:,None]*norm
    cuts=[];cuff={}
    for side in 'RL':
        W=r['hand_'+side];A=unit(W-r['forearm_'+side]);U=unit(np.cross(A,[1.,0.,0.]));V=np.cross(A,U)
        TF=g['vertices'][g['triangles'][g['materials']==3]]
        TF=TF[(TF.mean(1)[:,1]<0) if side=='R'else(TF.mean(1)[:,1]>0)]
        # True gloves start -0.195cm from wrist. A garment end at +0.05cm is
        # a 2.45mm overlap over the physical glove cuff, not over the palm.
        limit=.05;Q=cross_section(TF,W,A,limit);assert len(Q)>12
        q=(Q-W)@np.column_stack([U,V]);H=ConvexHull(q)
        assert np.all(H.equations[:,2]<0.) # wrist center inside actual ring
        ids=np.flatnonzero(z['arm_'+side+'_source_mask']);w=cloth[ids]-W;s=w@A
        ix=ids[(s>=-3.)&(s<=.5)]
        o=cloth[ix]-W;st=o@A;radial=o-st[:,None]*A;rr=np.linalg.norm(radial,axis=1);D0=radial/rr[:,None]
        uv=D0@np.column_stack([U,V]);dot=uv@H.equations[:,:2].T
        rad=np.min(np.divide(-H.equations[:,2],dot,out=np.full_like(dot,np.inf),where=dot>1e-8),axis=1)
        assert np.isfinite(rad).all()
        # Never pinch wrist anatomy. At terminal cuff, cover actual ring by
        # a 1.2mm fabric ease and blend out over the last 3cm of the sleeve.
        goal=np.maximum(rr,rad+.12)
        k=np.clip((st+3.)/3.,0.,1.);k=k*k*(3.-2.*k)
        delta=(goal-rr)*k
        cloth[ix]+=delta[:,None]*D0
        cuff[side]=dict(source_region_vertices=len(ix),max_outward_cuff_cm=float(delta.max(initial=0.)),cut_limit_cm=limit,glove_ring_plane_vertices=len(Q),measured_ring_cross_bounds_cm=[q.min(0).tolist(),q.max(0).tolist()])
        cuts.append(('wrist_'+side,z['arm_'+side+'_source_mask'],W,A,limit))
        O=r['foot_'+side];A=-unit(r['shin_'+side]-O)
        cuts.append(('ankle_'+side,z['leg_'+side+'_source_mask'],O,A,-2.5))
    cuts.append(('collar',body,np.array([0.,0.,64.]),np.array([0.,0.,1.]),0.))
    # Convert official Blender UV convention into glTF before assembly.
    uv=z['UV_UVMap'][z['triangle_loops']].copy();uv[:,:,1]=1.-uv[:,:,1]
    c=clip_hidden_body(cloth,f,uv,z['joints'],z['weights'],mask,cuts)
    q=c['vertices'];faces=c['triangles'];cent=q[faces].mean(1)
    # Subtle team-neutral scarlet outer shoulder panels. No copied branding.
    lateral=abs(cent[:,1]);paint=(cent[:,2]>25.)&(cent[:,2]<52.)&(lateral>16.)&(cent[:,0]>-11.)
    mats=np.where(paint,1,0).astype(np.int64)
    data={k:c[k]for k in ('vertices','triangles','triangle_uv','joints','weights','original_vertex_ids','original_face_ids','cut_face_labels')}
    data.update(materials=mats,rest_positions=z['rest_positions'],names=z['names'],parent_names=z['parent_names'],canonical_component_axes=z['canonical_component_axes'])
    np.savez_compressed(out,**data)
    sh=lambda q:hashlib.sha256(q.read_bytes()).hexdigest()
    pr=dict(source_body_bind_sha256=sh(src),gear_sha256=sh(gear),output_sha256=sh(out),body_vertices=len(q),body_faces=len(faces),
        garment_design_approx_cm=dict(general=.20,distal_ankle=.10,neck=.12,max_local_positive_drape=.55),
        garment_only_max_outward_cm=float(np.linalg.norm(cloth-v,axis=1).max()),cuffs=cuff,cut_new_vertices=c['cut_new_vertices'],cut_dropped_faces=c['cut_dropped_faces'],
        face_materials={int(i):int((mats==i).sum())for i in np.unique(mats)},original_topology_only_trimmed_hidden_anatomy=True,
        limitation='Geometric cloth candidate, no visual, self/vehicle/gear fit, dynamic seam or production claim. Source naked core is not rendered.')
    proof.write_text(json.dumps(pr,indent=2));print(json.dumps(pr))
if __name__=='__main__':main()
