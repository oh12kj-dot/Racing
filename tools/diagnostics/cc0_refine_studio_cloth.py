"""Visible suit front panel refinement; preserve adult core and all gear.

The shirt-like anatomical pec valley is bridged by fabric, not shrunk.
Use actual final cloth sections, positive outward-only front drape, then
true material boundary clipping for a clean upper sleeve race-suit accent.
"""
from pathlib import Path
import hashlib,json
import numpy as np
from scipy.spatial import ConvexHull

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    src=p/'single-178-clothed-official-candidate-v3.npz';body=p/'cc0-cuff-following-elastic-hem.npz';out=p/'single-178-clothed-official-studio-v3.npz';proof=out.with_suffix('.json')
    assert not out.exists() and not proof.exists()
    z=np.load(src,allow_pickle=False);B=np.load(body,allow_pickle=False)
    v=z['vertices'].copy();j=z['joints'];w=z['weights'];f=z['triangles'];mat=z['materials'];uv=z['triangle_uv']
    n=len(B['vertices']);nf=len(B['triangles']);r=dict(zip(z['names'],z['rest_positions']))
    # Actual front garment panels bridge the chest centre. Derive outer cloth
    # cross-section from each horizontal contour, no negative displacement.
    bodyT=v[f[:nf]];slices=[]
    for h in np.arange(26.,46.01,.5):
        d=bodyT[:,:,2]-h;pp=[]
        for x,y in ((0,1),(1,2),(2,0)):
            k=d[:,x]*d[:,y]<0;a=bodyT[k,x];b=bodyT[k,y];alpha=d[k,x]/(d[k,x]-d[k,y]);pp.extend(a+alpha[:,None]*(b-a))
        q=np.asarray(pp);q=q[(abs(q[:,1])<13.)&(q[:,0]>0.)]
        assert len(q)>4
        H=ConvexHull(q[:,:2]);slices.append((h,H.equations))
    def front_extent(h,y):
        x=(h-26.)/.5;i=min(int(x),len(slices)-2);t=x-i
        def extent(i):
            H=slices[i][1];q=H[H[:,0]>1e-8]
            return float(np.min((-q[:,1]*y-q[:,2])/q[:,0]))
        return (1.-t)*extent(i)+t*extent(i+1)
    dd=np.zeros(n)
    for i in np.flatnonzero((v[:n,2]>=26.)&(v[:n,2]<=46.)&(abs(v[:n,1])<11.)&(v[:n,0]>1.)):
        x,y,h=v[i];en=front_extent(h,y);k=np.clip((h-26.)/5.,0.,1.)*np.clip((46.-h)/5.,0.,1.)*np.clip((11.-abs(y))/4.,0.,1.)
        # Mild 0.8mm ease beyond the actual fabric convex upper envelope.
        # No inward movement, no global scaling, no lower-body/gear edits.
        dd[i]=min(1.2,max(0.,en+.08-x))*k
    v[:n,0]+=dd
    assert np.array_equal(v[n:],z['vertices'][n:])
    # Material line coordinates based on the actual real shoulder/arm.
    # Interpolated continuous scalar on source triangle edges; split only the
    # colour boundary, no geometry movement, no red jagged face classification.
    field=np.full(len(v),-1.)
    names=np.array(z['names'])[j]
    for s in 'RL':
        O=r['upperarm_'+s];D=r['forearm_'+s]-O;D/=np.linalg.norm(D)
        t=(v[:n]-O)@D;lat=abs(v[:n,1]);upper=(w[:n]*(names[:n]=='upperarm_'+s)).sum(1)
        side=(v[:n,1]<0)if s=='R'else(v[:n,1]>0)
        raw=np.minimum.reduce([t-1.5,17.5-t,(upper-.70)*12.,lat-17.])
        field[:n]=np.maximum(field[:n],np.where(side,raw,-1.))
    V=list(v);J=list(j);W=list(w);F=[];M=[];U=[];splits={}
    def edge(i,jj,a):
        # Same source edge shares the generated vertex. UV remains per-corner.
        k=tuple(sorted((int(i),int(jj))))
        if k in splits:return splits[k]
        id=len(V);splits[k]=id;V.append((1-a)*v[i]+a*v[jj])
        q={}
        for ind,wt,coef in [(j[i],w[i],1-a),(j[jj],w[jj],a)]:
            for b,p0 in zip(ind,wt):q[int(b)]=q.get(int(b),0.)+coef*float(p0)
        q=sorted(q.items(),key=lambda a:-a[1]);assert sum(x[1]for x in q[4:])<1e-5
        q=q[:4];q.extend([(0,0.)]*(4-len(q)));ss=np.array([x[1]for x in q]);ss/=ss.sum();J.append(np.array([x[0]for x in q]));W.append(ss);return id
    for k,(a,u) in enumerate(zip(f,uv)):
        if k>=nf:F.append(a);M.append(mat[k]);U.append(u);continue
        vals=field[a]
        if np.all(vals>=0.)or np.all(vals<=0.):
            F.append(a);M.append(1 if np.all(vals>=0.) else 0);U.append(u);continue
        for sign in (-1.,1.):
            poly=[]
            for i,l in ((0,1),(1,2),(2,0)):
                s=vals[i]*sign;t=vals[l]*sign
                if s>=0.:poly.append((int(a[i]),u[i]))
                if s*t<0:
                    b=float(s/(s-t));poly.append((edge(a[i],a[l],b),(1-b)*u[i]+b*u[l]))
            for i in range(1,len(poly)-1):
                ff=[poly[0][0],poly[i][0],poly[i+1][0]];q=np.array([V[b]for b in ff])
                if np.linalg.norm(np.cross(q[1]-q[0],q[2]-q[0]))<1e-10:continue
                F.append(ff);M.append(1 if sign>0. else 0);U.append([poly[0][1],poly[i][1],poly[i+1][1]])
    V=np.asarray(V);F=np.asarray(F);M=np.asarray(M);U=np.asarray(U)
    data={k:z[k]for k in ('names','parent_names','rest_positions','canonical_component_axes')}
    data.update(vertices=V,triangles=F,triangle_uv=U,joints=np.asarray(J),weights=np.asarray(W),materials=M)
    np.savez_compressed(out,**data)
    sh=lambda q:hashlib.sha256(q.read_bytes()).hexdigest()
    pr=dict(source_sha256=sh(src),output_sha256=sh(out),chest_front_only_outward_rows=int((dd>1e-9).sum()),chest_drape_max_cm=float(dd.max()),material_only_split_vertices=len(splits),triangles=len(F),existing_gear_vertices_exact=True,unchanged_body_source_lower=True,limitation='Diagnostic front garment panel for actual shape inspection. Must revalidate changed torso/arm mesh against previous upper proof before release.')
    proof.write_text(json.dumps(pr,indent=2));print(json.dumps(pr))
if __name__=='__main__':main()
