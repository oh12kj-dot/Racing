"""Bind actual lower garment cuff to its protective boot, then measure the
physical shoe-entry intersection envelope (not arbitrary triangle removal)."""
from pathlib import Path
import argparse,json,hashlib
import numpy as np
from scipy.spatial import ConvexHull
from road_v2_geometry import TriangleHash,SkinModel,deform_skin

def model(z):
    return SkinModel(z['vertices'],z['triangles'],z['joints'],z['weights'],tuple(z['names']),z['rest_positions'],tuple(z['parent_names']),z['materials'])

def intersection_points(A,B):
    out=[]
    for T,S in ((A,B),(B,A)):
        N=np.cross(S[1]-S[0],S[2]-S[0]);d=(T-S[0])@N
        inv=np.linalg.pinv(np.column_stack([S[1]-S[0],S[2]-S[0]]))
        for i,j in ((0,1),(1,2),(2,0)):
            if d[i]*d[j]<0:
                q=T[i]+d[i]/(d[i]-d[j])*(T[j]-T[i]);b=inv@(q-S[0])
                if min(b)>=-1e-7 and sum(b)<=1+1e-7:out.append(q)
    return out

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    src=p/'official-male-clothed-body-first-v3.npz'
    bound=p/'official-male-clothed-body-first-v3-ankle-cuff-bind.npz'
    output=p/'cc0-boot-entry-measured-cuff-contact-envelope.json'
    assert not bound.exists() and not output.exists()
    z=np.load(src,allow_pickle=False);v=z['vertices'];J=z['joints'].copy();W=z['weights'].copy();R=dict(zip(z['names'],z['rest_positions']))
    for s in 'RL':
        name='foot_'+s;idx=list(z['names']).index(name);A=R['shin_'+s]-R[name];A/=np.linalg.norm(A);t=(v-R[name])@A
        tag=np.char.endswith(z['names'][J],'_'+s)&(np.char.startswith(z['names'][J],'shin_')|np.char.startswith(z['names'][J],'foot_'))
        ids=np.flatnonzero(np.all((W<1e-9)|tag,axis=1)&(t<8.5)&(t>=2.5-1e-7))
        a=np.clip((8.5-t[ids])/6.,0.,1.);a=a*a*(3.-2.*a)
        for i,x in zip(ids,a):
            ww={int(k):float(q*(1-x)) for k,q in zip(J[i],W[i]) if q>1e-9};ww[idx]=ww.get(idx,0.)+x
            tt=sorted(ww.items(),key=lambda q:-q[1]);tt.extend([(0,0.)]*(4-len(tt)));J[i]=[k for k,q in tt];W[i]=[q for k,q in tt]
        print(s,'changed cuff weights',len(ids))
    data={k:z[k]for k in z.files};data.update(joints=J,weights=W)
    np.savez_compressed(bound,**data)
    z=np.load(bound,allow_pickle=False);g=np.load(p/'helmet-corrected-gear-v3.npz',allow_pickle=False)
    m=model(z);gear=model(g);R=m.rest;contacts={s:[]for s in 'RL'}
    for label,file in [('neutral',None),('crest','cc0-crest-upper-neutral-final-v3-proof.json')]:
        if file:
            raw=json.loads((p/file).read_text());P={n:(np.asarray(a['rotation_from_reference']),np.asarray(a['position_cm']))for n,a in raw['pose'].items()};q=deform_skin(m,P);gp=deform_skin(gear,P)
        else:q=m.vertices;gp=gear.vertices
        for s in 'RL':
            name='foot_'+s;idx=m.names.index(name);F=gear.triangles;ids=np.flatnonzero((gear.materials==4)&np.all(np.any((gear.joints[F]==idx)&(gear.weights[F]>.99),axis=2),axis=1));T=q[m.triangles];G=gp[F[ids]];pairs=TriangleHash(G,3.).intersection_pairs(T)
            Q=[]
            for i,j in pairs:
                pts=intersection_points(T[i],G[j])
                if pts:
                    X=np.asarray(pts)
                    if file:D,O=P[name];X=(X-O)@D
                    else:X=X-R[name]
                    Q.extend(X)
            Q=np.asarray(Q);assert Q[:,2].min()>1.5
            contacts[s].extend(Q.tolist())
    res={}
    for s in 'RL':
        O=R['foot_'+s];A=R['shin_'+s]-O;A/=np.linalg.norm(A);ids=np.unique(z['triangles'][z['cut_face_labels']=='ankle_'+s]);q=z['vertices'][ids]-O;q=q[abs(q@A-2.5)<1e-7]
        points=np.r_[q,np.asarray(contacts[s])];h=ConvexHull(points[:,:2]);res[s]=dict(points=contacts[s],hull=points[h.vertices,:2].tolist(),actual_plane_bounds=[points.min(0).tolist(),points.max(0).tolist()],outline_area_cm2=h.volume)
    output.write_text(json.dumps(res,indent=2))
if __name__=='__main__':main()
